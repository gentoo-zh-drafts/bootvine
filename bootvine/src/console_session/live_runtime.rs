use std::{future::Future, path::PathBuf, rc::Rc, time::Duration};

use bootvine_screen::{
    boot_model::{BootJobs, ConsolePrompt, Phase, RootRequest, Scope},
    boot_view::console_palette::ConsoleLook,
    screen_components::{
        boot_screen::BootScreen,
        console_claim::{ConsoleClaim, ConsoleMessage, Foreground, ForegroundOutcome, OwnConsole},
        handover::Handover,
        password_request::{PasswordAnswer, PromptAsker, PromptDeadline},
        prompt::{Prompt, PromptMessage},
        screen_application::{BootWatch, Command, Message},
    },
    screen_settings::{color_scheme::ColorSettings, config_file::Timing},
    service_manager::ServiceManager,
};
use futures::{
    FutureExt, Stream, StreamExt,
    stream::{self, select},
};
use rustix::stdio::stdin;
use tracing::{info, warn};

use crate::console_session::{
    console_takeover::{HeldTerminal, KernelConsole, StdinTerminal, console_look, keep_raw_mode},
    monotonic_clock::monotonic_now,
    origin_reading::read_boot_origin,
    resume_console::{BOOTVINE_TERMINAL_NUMBER, resume_marker_presence},
    run_error::RunError,
    screen_loop::{Performed, ScreenInputs, ScreenRuntime},
    stream_sources::{
        ConsoleContentWatch, console_overwrite_inputs, key_inputs, resume_marker_inputs,
        terminal_switch_inputs, termination_inputs,
    },
    terminal_font_coverage::{probe_hosted_terminal_glyphs, probe_hosted_terminal_palette},
};

enum ConsoleContents {
    Watched(Rc<ConsoleContentWatch>),
    Unwatched,
}

impl ConsoleContents {
    fn open_for_terminal(stdin_terminal: StdinTerminal) -> Self {
        let StdinTerminal::VirtualConsole(console_number) = stdin_terminal else {
            info!("not on a virtual console, not watching for writes by other programs");
            return Self::Unwatched;
        };
        Self::Watched(
            ConsoleContentWatch::open(console_number)
                .expect("the contents of bootvine's virtual console are readable"),
        )
    }
}

pub struct StartedScreen<Manager: ServiceManager> {
    pub runtime: LiveRuntime<Manager>,
    pub model: BootWatch,
}

pub struct LiveSettings {
    pub scope: Scope,
    pub phase: Phase,
    pub target: RootRequest,
    pub colors: ColorSettings,
    pub timing: Timing,
}

pub struct LiveRuntime<Manager: ServiceManager> {
    service_manager: Manager,
    scope: Scope,
    phase: Phase,
    target: RootRequest,
    stdin_terminal: StdinTerminal,
    held_terminal: HeldTerminal,
    kernel: KernelConsole,
    console_contents: ConsoleContents,
    hosted_look: ConsoleLook,
}

impl From<&HeldTerminal> for Foreground {
    fn from(held_terminal: &HeldTerminal) -> Self {
        match held_terminal {
            HeldTerminal::Holding(_) => Self::Switching,
            HeldTerminal::Hosted => Self::Holding,
            HeldTerminal::StayingBehind => Self::StayingBehind,
        }
    }
}

enum ManagerRequest {
    AnswerPassword {
        file: PathBuf,
        answer: PasswordAnswer,
    },
    ShellStart,
    DisplayManager,
}

async fn ask_manager<Manager: ServiceManager>(
    service_manager: Manager,
    request: ManagerRequest,
) -> Result<Vec<Message>, RunError>
where
    Manager::ManagerError: Into<RunError>,
{
    Ok(vec![match request {
        ManagerRequest::AnswerPassword { file, answer } => {
            match service_manager.answer_password(answer).await {
                Ok(()) => {
                    info!(path = %file.display(), "answered a password prompt");
                    Message::Prompt(PromptMessage::AnswerDelivered(file))
                }
                Err(error) => {
                    warn!(path = %file.display(), error = %error, "cannot answer the password prompt");
                    Message::Prompt(PromptMessage::AnswerUndelivered(file))
                }
            }
        }
        ManagerRequest::ShellStart => {
            Message::ShellQueryAnswered(service_manager.shell_start().await.map_err(Into::into)?)
        }
        ManagerRequest::DisplayManager => Message::DisplayManagerAnswered(
            service_manager
                .display_manager()
                .await
                .map_err(Into::into)?,
        ),
    }])
}

impl<Manager: ServiceManager> LiveRuntime<Manager>
where
    Manager::ManagerError: Into<RunError>,
{
    pub fn start(
        service_manager: Manager,
        settings: LiveSettings,
    ) -> Result<StartedScreen<Manager>, RunError> {
        let stdin_terminal = StdinTerminal::try_from(stdin())
            .expect("naming the terminal on stdin fails only when there is none");
        let (kernel, held_terminal) = match settings.scope {
            Scope::System
                if matches!(stdin_terminal, StdinTerminal::VirtualConsole(_))
                    && service_manager
                        .console_prompt()
                        .map_err(Into::<RunError>::into)?
                        == ConsolePrompt::Showing =>
            {
                info!("a password prompt is already showing, staying behind it");
                (KernelConsole::quiet(), HeldTerminal::StayingBehind)
            }
            Scope::System => (KernelConsole::quiet(), HeldTerminal::take(stdin_terminal)),
            Scope::User => (KernelConsole::LeftAsIs, HeldTerminal::take(stdin_terminal)),
        };
        let hosted_look = match stdin_terminal {
            #[cfg(feature = "fontconfig")]
            StdinTerminal::OtherTerminal => ConsoleLook {
                glyph_table: Rc::new(probe_hosted_terminal_glyphs()?),
                console_palette: probe_hosted_terminal_palette(),
            },
            #[cfg(not(feature = "fontconfig"))]
            StdinTerminal::OtherTerminal => ConsoleLook {
                glyph_table: Rc::new(probe_hosted_terminal_glyphs()),
                console_palette: probe_hosted_terminal_palette(),
            },
            StdinTerminal::VirtualConsole(_) | StdinTerminal::NotATerminal => {
                ConsoleLook::default()
            }
        };
        let own_console = match (stdin_terminal, settings.scope) {
            (StdinTerminal::VirtualConsole(number), _) => OwnConsole::Virtual(number),
            (StdinTerminal::OtherTerminal, Scope::System) => {
                OwnConsole::Hosted(BOOTVINE_TERMINAL_NUMBER)
            }
            (StdinTerminal::OtherTerminal, Scope::User) | (StdinTerminal::NotATerminal, _) => {
                OwnConsole::Elsewhere
            }
        };
        let model = BootWatch {
            boot_screen: BootScreen::new(
                BootJobs::new(settings.phase, &service_manager.vocabulary()),
                settings.timing,
                monotonic_now(),
            ),
            boot_origin: read_boot_origin(),
            color_settings: settings.colors,
            watch_scope: settings.scope,
            password_prompt: Prompt::default(),
            console_claim: ConsoleClaim::new(
                own_console,
                Foreground::from(&held_terminal),
                resume_marker_presence(),
                console_look(stdin_terminal, hosted_look.clone()),
            ),
            handover_state: Handover::Watching,
        };
        let runtime = Self {
            service_manager,
            scope: settings.scope,
            phase: settings.phase,
            target: settings.target,
            stdin_terminal,
            held_terminal,
            kernel,
            console_contents: ConsoleContents::open_for_terminal(stdin_terminal),
            hosted_look,
        };
        Ok(StartedScreen { runtime, model })
    }
}

impl<Manager: ServiceManager> Drop for LiveRuntime<Manager> {
    fn drop(&mut self) {
        let console_prompt = self
            .service_manager
            .console_prompt()
            .inspect_err(
                |error| warn!(error = %error, "cannot tell whether a password prompt is showing"),
            )
            .ok();
        if console_prompt == Some(ConsolePrompt::Showing) {
            info!("leaving a password prompt to the console agent on this terminal");
            self.held_terminal.stay_switched();
        }
    }
}

impl<Manager: ServiceManager> ScreenRuntime for LiveRuntime<Manager>
where
    Manager::ManagerError: Into<RunError>,
{
    fn perform(
        &mut self,
        command: Command,
    ) -> Performed<impl Future<Output = Result<Vec<Message>, RunError>> + use<Manager>> {
        let ask = |request| ask_manager(self.service_manager.clone(), request);
        match command {
            Command::TakeForeground => {
                self.held_terminal = HeldTerminal::take(self.stdin_terminal);
                Performed::Now(vec![Message::Console(ConsoleMessage::ForegroundTaken(
                    match self.held_terminal {
                        HeldTerminal::Holding(_) | HeldTerminal::Hosted => ForegroundOutcome::Taken,
                        HeldTerminal::StayingBehind => ForegroundOutcome::Refused,
                    },
                ))])
            }
            Command::ActivateOwnTerminal => Performed::Now(match &self.held_terminal {
                HeldTerminal::Holding(held) => vec![Message::Console(
                    ConsoleMessage::OwnTerminalPlaced(held.insist()),
                )],
                HeldTerminal::Hosted | HeldTerminal::StayingBehind => Vec::new(),
            }),
            Command::QuietKernel => {
                self.kernel.keep_quiet();
                Performed::Now(Vec::new())
            }
            Command::InspectConsole => {
                match &self.held_terminal {
                    HeldTerminal::Holding(_) => keep_raw_mode(),
                    HeldTerminal::Hosted | HeldTerminal::StayingBehind => {}
                }
                Performed::Now(vec![Message::Console(ConsoleMessage::Inspected {
                    kernel: self.kernel.level(),
                    look: console_look(self.stdin_terminal, self.hosted_look.clone()),
                })])
            }
            Command::ReadOrigin => Performed::Now(vec![Message::OriginRead(read_boot_origin())]),
            Command::StayInFront => {
                self.held_terminal.stay_switched();
                Performed::Now(Vec::new())
            }
            Command::StepAside => {
                self.held_terminal = HeldTerminal::StayingBehind;
                Performed::Now(Vec::new())
            }
            Command::SendAnswer { file, answer } => {
                Performed::Later(ask(ManagerRequest::AnswerPassword { file, answer }))
            }
            Command::AskShellStarting => Performed::Later(ask(ManagerRequest::ShellStart)),
            Command::AskDisplayManagerState => {
                Performed::Later(ask(ManagerRequest::DisplayManager))
            }
        }
    }

    fn inputs(
        &self,
    ) -> Result<
        ScreenInputs<
            impl Stream<Item = Result<Vec<Message>, RunError>> + use<Manager>,
            impl Stream<Item = Message> + use<Manager>,
        >,
        RunError,
    > {
        let boot_batches = self
            .service_manager
            .boot_changes(self.phase, self.scope, self.target.clone())
            .map(|batch| {
                batch
                    .map(|changes| vec![Message::Boot(changes)])
                    .map_err(Into::into)
            });
        let key_batches = key_inputs()?.map(|batch| batch.map_err(RunError::from));
        let system_batches = match self.scope {
            Scope::System => Some(select(
                self.service_manager.password_requests().map(|listed| {
                    Ok(vec![Message::PasswordRequestsListed(
                        listed.map_err(Into::into)?,
                    )])
                }),
                self.service_manager.console_prompts().map(|prompt| {
                    Ok(vec![Message::Console(ConsoleMessage::PromptChanged(
                        prompt.map_err(Into::into)?,
                    ))])
                }),
            )),
            Scope::User => None,
        };
        let resume_markers = match self.scope {
            Scope::System => resume_marker_inputs()?,
            Scope::User => None,
        };
        let console_writes = match &self.console_contents {
            ConsoleContents::Watched(watch) => Some(console_overwrite_inputs(Rc::clone(watch))),
            ConsoleContents::Unwatched => None,
        };
        let console_batches = select(
            stream::iter(terminal_switch_inputs()?).flatten(),
            stream::iter(resume_markers).flatten(),
        )
        .map(|console_input| Ok(vec![console_input?]));
        Ok(ScreenInputs {
            batches: select(
                select(boot_batches, key_batches),
                select(stream::iter(system_batches).flatten(), console_batches),
            ),
            messages: select(
                termination_inputs()?,
                stream::iter(console_writes).flatten(),
            ),
        })
    }

    fn abandonment(
        &self,
        deadline: PromptDeadline,
        asker: PromptAsker,
    ) -> impl Future<Output = Result<(), RunError>> + use<Manager> {
        self.service_manager
            .password_abandoned(deadline, asker)
            .map(|abandoned| abandoned.map_err(Into::into))
    }

    fn now(&self) -> Duration {
        monotonic_now()
    }

    fn drawn(&mut self) {
        if let ConsoleContents::Watched(watch) = &self.console_contents {
            watch.forget_own_writes();
        }
    }
}
