use std::{
    fs,
    future::{Future, pending},
    io,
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
use futures::{
    Stream, StreamExt,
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
use tracing::warn;
use zeroize::Zeroizing;

use crate::{
    descriptor_streams::{DirectoryWatch, directory_changes},
    monotonic_clock::monotonic_now,
    stable_descriptor_registration::register_descriptor,
};

const RUNTIME_DIRECTORY: &str = "/run/systemd";
const REQUESTS: &str = "/run/systemd/ask-password";
const REQUEST_PREFIX: &str = "ask.";
const ASK_SECTION: &str = "Ask";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RequestFile {
    Pending(PasswordRequest),
    Withdrawn,
    Forbidden,
    Malformed,
}

#[must_use]
pub(crate) fn parse_request(file: &Path, text: &str) -> RequestFile {
    let verbatim_values = ParseOption {
        enabled_quote: false,
        enabled_escape: false,
        ..ParseOption::default()
    };
    let request_ini = match Ini::load_from_str_opt(text, verbatim_values) {
        Ok(request_ini) => request_ini,
        Err(error) => {
            warn!(path = %file.display(), error = %error, "password request is not an ini file");
            return RequestFile::Malformed;
        }
    };
    let ask_section = request_ini.section(Some(ASK_SECTION));
    let field = |key: &str| ask_section.and_then(|section| section.get(key));
    let flag = |key: &str| field(key).map_or(RequestFlag::Absent, RequestFlag::from);
    let Some(socket) = field("Socket") else {
        warn!(path = %file.display(), "password request names no socket");
        return RequestFile::Malformed;
    };
    let not_after = match field("NotAfter").map(str::parse) {
        None | Some(Ok(0)) => PromptDeadline::Never,
        Some(Ok(micros)) => PromptDeadline::At(Duration::from_micros(micros)),
        Some(Err(error)) => {
            warn!(path = %file.display(), error = %error, "password request has an unreadable NotAfter");
            return RequestFile::Malformed;
        }
    };
    let asker = match field("PID").map(str::parse::<i32>) {
        None => PromptAsker::Unnamed,
        Some(Ok(raw)) if raw > 0 => PromptAsker::Process(raw),
        Some(Ok(raw)) => {
            warn!(path = %file.display(), pid = raw, "password request names an impossible PID");
            return RequestFile::Malformed;
        }
        Some(Err(error)) => {
            warn!(path = %file.display(), error = %error, "password request has an unreadable PID");
            return RequestFile::Malformed;
        }
    };
    RequestFile::Pending(PasswordRequest {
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
    })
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

async fn request_directory() -> DirectoryWatch {
    let runtime_changes = DirectoryWatch::open(RUNTIME_DIRECTORY)
        .and_then(directory_changes)
        .expect("the runtime directory of systemd can be watched");
    let opened = stream::once(ready(()))
        .chain(runtime_changes)
        .filter_map(|()| {
            ready(match DirectoryWatch::open(REQUESTS) {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => None,
                watched => Some(watched.expect("the password request directory can be watched")),
            })
        });
    pin!(opened)
        .next()
        .await
        .expect("a directory watch never ends")
}

pub(crate) fn password_request_stream() -> impl Stream<Item = Vec<PasswordRequest>> + 'static {
    stream::once(request_directory()).flat_map(|watch| {
        let changes = directory_changes(watch).expect("the runtime accepts an inotify descriptor");
        stream::once(ready(()))
            .chain(changes)
            .map(|()| awaited_requests())
    })
}

#[must_use]
pub(crate) fn console_prompt() -> ConsolePrompt {
    if request_files().is_empty() {
        ConsolePrompt::Absent
    } else {
        ConsolePrompt::Showing
    }
}

fn request_files() -> Vec<PathBuf> {
    let entries = match fs::read_dir(REQUESTS) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        listing => listing.expect("the password request directory of systemd is readable"),
    };
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.expect("the entries of the password request directory are readable"))
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(REQUEST_PREFIX))
        })
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
}

fn read_request(file: &Path) -> io::Result<RequestFile> {
    match fs::read_to_string(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(RequestFile::Withdrawn),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Ok(RequestFile::Forbidden),
        contents => Ok(parse_request(file, &contents?)),
    }
}

fn asker_process(asker: PromptAsker) -> Option<Pid> {
    match asker {
        PromptAsker::Process(raw) => Some(Pid::from_raw(raw).expect("parsed PIDs are positive")),
        PromptAsker::Unnamed => None,
    }
}

fn status(request: &PasswordRequest) -> PromptStatus {
    if let PromptDeadline::At(deadline) = request.not_after
        && monotonic_now() > deadline
    {
        return PromptStatus::Abandoned;
    }
    let Some(asker) = asker_process(request.asker) else {
        return PromptStatus::Awaited;
    };
    match test_kill_process(asker) {
        Err(Errno::SRCH) => PromptStatus::Abandoned,
        Ok(()) | Err(Errno::PERM) => PromptStatus::Awaited,
        Err(error) => panic!("probing the process that asked for a password failed: {error}"),
    }
}

#[must_use]
pub(crate) fn awaited_requests() -> Vec<PasswordRequest> {
    request_files()
        .iter()
        .filter_map(
            |file| match read_request(file).expect("password request files are readable") {
                RequestFile::Pending(request) => Some(request),
                RequestFile::Withdrawn | RequestFile::Forbidden | RequestFile::Malformed => None,
            },
        )
        .filter(|request| status(request) == PromptStatus::Awaited)
        .collect()
}

pub(crate) fn until_abandoned(
    deadline: PromptDeadline,
    asker: PromptAsker,
) -> impl Future<Output = ()> + 'static {
    #[expect(
        clippy::disallowed_methods,
        reason = "a password request past its deadline has no time left"
    )]
    let remaining = match deadline {
        PromptDeadline::At(deadline) => {
            PromptDeadline::At(deadline.saturating_sub(monotonic_now()))
        }
        PromptDeadline::Never => PromptDeadline::Never,
    };
    let asker_watch = match asker_process(asker) {
        None => AskerWatch::NoAsker,
        Some(asker) => match pidfd_open(asker, PidfdFlags::NONBLOCK) {
            Err(Errno::SRCH) => AskerWatch::AlreadyGone,
            opened => AskerWatch::Watching(
                register_descriptor(
                    opened.expect("a pidfd opens for any live process"),
                    Interest::READABLE,
                )
                .expect("the runtime accepts a pidfd"),
            ),
        },
    };
    async move {
        let deadline_passed = async move {
            match remaining {
                PromptDeadline::At(remaining) => sleep(remaining).await,
                PromptDeadline::Never => pending::<()>().await,
            }
        };
        let asker_exited = async move {
            match asker_watch {
                AskerWatch::Watching(pidfd) => {
                    drop(
                        pidfd
                            .readable()
                            .await
                            .expect("the runtime keeps polling a registered pidfd"),
                    );
                }
                AskerWatch::AlreadyGone => {}
                AskerWatch::NoAsker => pending::<()>().await,
            }
        };
        select(pin!(deadline_passed), pin!(asker_exited)).await;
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

#[cfg(test)]
mod tests {
    use super::*;

    const CRYPTSETUP_ASK: &str = concat!(
        "[Ask]\n",
        "PID=1\n",
        "Socket=/run/systemd/ask-password/sck.1\n",
        "AcceptCached=1\n",
        "Echo=0\n",
        "NotAfter=0\n",
        "Message=Please enter passphrase for disk secret:\n",
        "Icon=drive-harddisk\n",
        "Id=cryptsetup:/dev/vdb\n",
    );

    #[test]
    fn reads_what_cryptsetup_asks() {
        assert_eq!(
            parse_request(Path::new("ask.x"), CRYPTSETUP_ASK),
            RequestFile::Pending(PasswordRequest {
                file: PathBuf::from("ask.x"),
                message: "Please enter passphrase for disk secret:".to_owned(),
                socket: PathBuf::from("/run/systemd/ask-password/sck.1"),
                typing_display: TypingDisplay::Masked,
                not_after: PromptDeadline::Never,
                asker: PromptAsker::Process(1),
                hint: RequestHint::Hidden,
            })
        );
    }

    #[test]
    fn ignores_requests_without_a_socket() {
        assert_eq!(
            parse_request(Path::new("ask.x"), "[Ask]\nMessage=hi\n"),
            RequestFile::Malformed
        );
    }

    #[test]
    fn a_nonzero_not_after_is_a_deadline() {
        let RequestFile::Pending(request) = parse_request(
            Path::new("ask.x"),
            "[Ask]\nSocket=/run/sck\nNotAfter=5000000\n",
        ) else {
            panic!("a request with a socket parses");
        };
        assert_eq!(
            request.not_after,
            PromptDeadline::At(Duration::from_secs(5))
        );
        assert_eq!(request.asker, PromptAsker::Unnamed);
    }

    #[test]
    fn rejects_requests_with_an_unreadable_pid() {
        assert_eq!(
            parse_request(Path::new("ask.x"), "[Ask]\nSocket=/run/sck\nPID=one\n"),
            RequestFile::Malformed
        );
        assert_eq!(
            parse_request(Path::new("ask.x"), "[Ask]\nSocket=/run/sck\nPID=0\n"),
            RequestFile::Malformed
        );
    }
}
