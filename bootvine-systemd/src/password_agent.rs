use std::{
    fs,
    future::{Future, pending},
    io,
    num::ParseIntError,
    os::{fd::OwnedFd, unix::net::UnixDatagram},
    path::{Path, PathBuf},
    pin::pin,
    time::Duration,
};

use bootvine_screen::{
    boot_model::ConsolePrompt,
    screen_components::password_request::{
        PasswordAnswer, PasswordRequest, PromptAsker, PromptDeadline, RequestHint, TypingDisplay,
    },
};
use bootvine_service_manager::monotonic_clock::monotonic_now;
use futures::{
    Stream, StreamExt, TryStreamExt,
    future::{ready, select},
    stream,
};
use ini::{Ini, ParseOption};
use rustix::{
    io::Errno,
    process::{Pid, PidfdFlags, pidfd_open, test_kill_process},
};
use tokio::{
    io::{Interest, unix::AsyncFd},
    time::sleep,
};
use zeroize::Zeroizing;

use crate::{
    descriptor_streams::{DirectoryWatch, directory_changes},
    stable_descriptor_registration::register_descriptor,
};

const RUNTIME_DIRECTORY: &str = "/run/systemd";
const REQUESTS: &str = "/run/systemd/ask-password";
const REQUEST_PREFIX: &str = "ask.";
const ASK_SECTION: &str = "Ask";

#[derive(Debug)]
pub(crate) enum RequestFile {
    Pending(PasswordRequest),
    Withdrawn,
    Forbidden,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RequestMalformation {
    #[error("is not an ini file: {0}")]
    NotIni(#[from] ini::ParseError),
    #[error("names no socket")]
    NoSocket,
    #[error("has an unreadable NotAfter: {0}")]
    UnreadableNotAfter(ParseIntError),
    #[error("names the impossible PID {asker_pid}")]
    ImpossiblePid { asker_pid: i32 },
    #[error("has an unreadable PID: {0}")]
    UnreadablePid(ParseIntError),
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum PasswordAgentError {
    #[error("watching {watched_directory} for password requests: {source}")]
    Watch {
        watched_directory: &'static str,
        source: io::Error,
    },
    #[error("listing the password requests: {0}")]
    Listing(io::Error),
    #[error("reading the password request {}: {source}", request_path.display())]
    Reading {
        request_path: PathBuf,
        source: io::Error,
    },
    #[error("the password request {} {malformation}", request_path.display())]
    Malformed {
        request_path: PathBuf,
        malformation: RequestMalformation,
    },
    #[error("probing the process that asked for a password: {0}")]
    AskerProbe(Errno),
    #[error("watching the process that asked for a password: {0}")]
    AskerWatch(io::Error),
}

pub(crate) fn parse_request(file: &Path, text: &str) -> Result<RequestFile, RequestMalformation> {
    let verbatim_values = ParseOption {
        enabled_quote: false,
        enabled_escape: false,
        ..ParseOption::default()
    };
    let request_ini = Ini::load_from_str_opt(text, verbatim_values)?;
    let ask_section = request_ini.section(Some(ASK_SECTION));
    let field = |key: &str| ask_section.and_then(|section| section.get(key));
    let flag = |key: &str| field(key).map_or(RequestFlag::Absent, RequestFlag::from);
    let Some(socket) = field("Socket") else {
        return Err(RequestMalformation::NoSocket);
    };
    let not_after = match field("NotAfter").map(str::parse) {
        None | Some(Ok(0)) => PromptDeadline::Never,
        Some(Ok(micros)) => PromptDeadline::At(Duration::from_micros(micros)),
        Some(Err(parse_error)) => return Err(RequestMalformation::UnreadableNotAfter(parse_error)),
    };
    let asker = match field("PID").map(str::parse::<i32>) {
        None => PromptAsker::Unnamed,
        Some(Ok(asker_pid)) if asker_pid > 0 => PromptAsker::Process(asker_pid),
        Some(Ok(asker_pid)) => return Err(RequestMalformation::ImpossiblePid { asker_pid }),
        Some(Err(parse_error)) => return Err(RequestMalformation::UnreadablePid(parse_error)),
    };
    Ok(RequestFile::Pending(PasswordRequest {
        file: file.to_owned(),
        message: field("Message").unwrap_or_default().to_owned(),
        socket: PathBuf::from(socket),
        typing_display: match (flag("Silent"), flag("Echo")) {
            (RequestFlag::Raised, _) => TypingDisplay::Silent,
            (RequestFlag::Absent, RequestFlag::Raised) => TypingDisplay::Plain,
            (RequestFlag::Absent, RequestFlag::Absent) => TypingDisplay::Masked,
        },
        not_after,
        asker,
        hint: RequestHint::Hidden,
    }))
}

enum RequestFlag {
    Raised,
    Absent,
}

impl From<&str> for RequestFlag {
    fn from(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "1" | "yes" | "y" | "true" | "t" | "on" => Self::Raised,
            _ => Self::Absent,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PromptStatus {
    Awaited,
    Abandoned,
}

enum AskerWatch {
    Watching(AsyncFd<OwnedFd>),
    AlreadyGone,
    NoAsker,
}

fn watch_error(watched_directory: &'static str) -> impl Fn(io::Error) -> PasswordAgentError {
    move |source| PasswordAgentError::Watch {
        watched_directory,
        source,
    }
}

async fn request_directory() -> Result<DirectoryWatch, PasswordAgentError> {
    let runtime_changes = DirectoryWatch::open(RUNTIME_DIRECTORY)
        .and_then(directory_changes)
        .map_err(watch_error(RUNTIME_DIRECTORY))?;
    let opened = stream::once(ready(()))
        .chain(runtime_changes)
        .filter_map(|()| {
            ready(match DirectoryWatch::open(REQUESTS) {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => None,
                watched => Some(watched.map_err(watch_error(REQUESTS))),
            })
        });
    pin!(opened)
        .next()
        .await
        .expect("a directory watch never ends")
}

pub(crate) fn password_request_stream()
-> impl Stream<Item = Result<Vec<PasswordRequest>, PasswordAgentError>> + 'static {
    stream::once(async {
        let watch = request_directory().await?;
        let changes = directory_changes(watch).map_err(watch_error(REQUESTS))?;
        Ok(stream::once(ready(()))
            .chain(changes)
            .map(|()| awaited_requests()))
    })
    .try_flatten()
}

pub(crate) fn console_prompt() -> Result<ConsolePrompt, PasswordAgentError> {
    Ok(if request_files()?.is_empty() {
        ConsolePrompt::Absent
    } else {
        ConsolePrompt::Showing
    })
}

fn request_files() -> Result<Vec<PathBuf>, PasswordAgentError> {
    let entries = match fs::read_dir(REQUESTS) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        listing => listing.map_err(PasswordAgentError::Listing)?,
    };
    let mut files: Vec<PathBuf> = entries
        .map(|entry| -> Result<Option<PathBuf>, PasswordAgentError> {
            let entry = entry.map_err(PasswordAgentError::Listing)?;
            Ok(entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(REQUEST_PREFIX))
                .then(|| entry.path()))
        })
        .filter_map(Result::transpose)
        .collect::<Result<_, _>>()?;
    files.sort();
    Ok(files)
}

fn read_request(file: &Path) -> Result<RequestFile, PasswordAgentError> {
    let contents = match fs::read_to_string(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(RequestFile::Withdrawn),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            return Ok(RequestFile::Forbidden);
        }
        read => read.map_err(|source| PasswordAgentError::Reading {
            request_path: file.to_owned(),
            source,
        })?,
    };
    parse_request(file, &contents).map_err(|malformation| PasswordAgentError::Malformed {
        request_path: file.to_owned(),
        malformation,
    })
}

fn asker_process(asker: PromptAsker) -> Option<Pid> {
    match asker {
        PromptAsker::Process(raw) => Some(Pid::from_raw(raw).expect("parsed PIDs are positive")),
        PromptAsker::Unnamed => None,
    }
}

fn status(request: &PasswordRequest) -> Result<PromptStatus, PasswordAgentError> {
    if let PromptDeadline::At(deadline) = request.not_after
        && monotonic_now() > deadline
    {
        return Ok(PromptStatus::Abandoned);
    }
    let Some(asker) = asker_process(request.asker) else {
        return Ok(PromptStatus::Awaited);
    };
    match test_kill_process(asker) {
        Err(Errno::SRCH) => Ok(PromptStatus::Abandoned),
        Ok(()) | Err(Errno::PERM) => Ok(PromptStatus::Awaited),
        Err(probe_error) => Err(PasswordAgentError::AskerProbe(probe_error)),
    }
}

pub(crate) fn awaited_requests() -> Result<Vec<PasswordRequest>, PasswordAgentError> {
    request_files()?
        .iter()
        .map(
            |file| -> Result<Option<PasswordRequest>, PasswordAgentError> {
                let RequestFile::Pending(request) = read_request(file)? else {
                    return Ok(None);
                };
                Ok(match status(&request)? {
                    PromptStatus::Awaited => Some(request),
                    PromptStatus::Abandoned => None,
                })
            },
        )
        .filter_map(Result::transpose)
        .collect()
}

pub(crate) fn until_abandoned(
    deadline: PromptDeadline,
    asker: PromptAsker,
) -> impl Future<Output = Result<(), PasswordAgentError>> + 'static {
    let remaining = match deadline {
        PromptDeadline::At(deadline) => {
            #[expect(
                clippy::disallowed_methods,
                reason = "a password request past its deadline has no time left"
            )]
            let time_left = deadline.saturating_sub(monotonic_now());
            PromptDeadline::At(time_left)
        }
        PromptDeadline::Never => PromptDeadline::Never,
    };
    let asker_watch = match asker_process(asker) {
        None => Ok(AskerWatch::NoAsker),
        Some(asker) => match pidfd_open(asker, PidfdFlags::NONBLOCK) {
            Err(Errno::SRCH) => Ok(AskerWatch::AlreadyGone),
            opened => opened
                .map_err(io::Error::from)
                .and_then(|pidfd| register_descriptor(pidfd, Interest::READABLE))
                .map(AskerWatch::Watching),
        },
    };
    async move {
        let asker_watch = asker_watch.map_err(PasswordAgentError::AskerWatch)?;
        let deadline_passed = async move {
            match remaining {
                PromptDeadline::At(remaining) => sleep(remaining).await,
                PromptDeadline::Never => pending::<()>().await,
            }
            Ok(())
        };
        let asker_exited = async move {
            match asker_watch {
                AskerWatch::Watching(pidfd) => pidfd.readable().await.map(drop),
                AskerWatch::AlreadyGone => Ok(()),
                AskerWatch::NoAsker => pending::<io::Result<()>>().await,
            }
        };
        let (prompt_ending, _) = select(pin!(deadline_passed), pin!(asker_exited))
            .await
            .factor_first();
        prompt_ending.map_err(PasswordAgentError::AskerWatch)
    }
}

pub(crate) fn send_answer(answer: &PasswordAnswer) -> io::Result<()> {
    let typed = answer.passphrase.expose();
    let mut packet = Zeroizing::new(Vec::with_capacity(typed.len() + 1));
    packet.push(b'+');
    packet.extend_from_slice(typed.as_bytes());
    UnixDatagram::unbound()?.send_to(&packet, &answer.socket)?;
    Ok(())
}
