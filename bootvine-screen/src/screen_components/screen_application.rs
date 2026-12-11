use std::{fmt::Debug, hash::Hash, path::PathBuf, rc::Rc, time::Duration};

use tracing::info;

use crate::{
    boot_model::{BootChange, BootProgress, Scope, ShellReadiness, boot_origin::BootOrigin},
    boot_view::{BootView, ScreenLook, ShellHandoverSummary},
    screen_components::{
        boot_screen::{BootScreen, BootScreenMessage, PhaseChange},
        component::{Component, Viewed},
        console_claim::{
            ConsoleClaim, ConsoleMessage, Foreground, ForegroundMove, Lending, OwnConsole,
            OwnTerminalPlacement, OwnTerminalSwitch, Refresh, TerminalSwitch,
        },
        handover::{DisplayManager, Handover, HandoverMessage, ShellStart, WatchEnding},
        passphrase_input::KeyPress,
        password_request::{PasswordAnswer, PasswordRequest, PromptAsker, PromptDeadline},
        prompt::{Prompt, PromptAction, PromptMessage},
    },
    screen_settings::color_scheme::ColorSettings,
};

pub struct BootWatch {
    pub boot_screen: BootScreen,
    pub boot_origin: BootOrigin,
    pub color_settings: ColorSettings,
    pub watch_scope: Scope,
    pub password_prompt: Prompt,
    pub console_claim: ConsoleClaim,
    pub handover_state: Handover,
}

#[derive(Debug)]
pub enum Message {
    Boot(Vec<BootChange>),
    Tick,
    KeyPressed(KeyPress),
    PasswordRequestsListed(Vec<PasswordRequest>),
    TerminalActivated(u16),
    OriginRead(BootOrigin),
    ShellQueryAnswered(ShellStart),
    DisplayManagerAnswered(DisplayManager),
    Terminated,
    Prompt(PromptMessage),
    Console(ConsoleMessage),
    Handover(HandoverMessage),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    TakeForeground,
    ActivateOwnTerminal,
    QuietKernel,
    InspectConsole,
    ReadOrigin,
    SendAnswer {
        file: PathBuf,
        answer: PasswordAnswer,
    },
    AskShellStarting,
    AskDisplayManagerState,
    StayInFront,
    StepAside,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Subscription {
    AbandonmentOf {
        file: PathBuf,
        deadline: PromptDeadline,
        asker: PromptAsker,
    },
    FrameTicks,
    DeadlineAt(Duration),
}

const _: () = {
    fn plain_data<Value: Clone + Eq + Debug>() {}
    fn diffable<Value: Clone + Eq + Hash + Debug>() {}
    let _ = plain_data::<Command>;
    let _ = diffable::<Subscription>;
};

pub enum ScreenView<'a> {
    Boot(BootView<'a>),
    ShellSummary(ShellHandoverSummary<'a>),
    Unchanged,
}

impl Component for BootWatch {
    type Message = Message;
    type Action = Vec<Command>;

    fn update(&mut self, message: Message, now: Duration) -> Vec<Command> {
        match message {
            Message::Boot(changes) => self.follow_boot_changes(changes, now),
            Message::Tick => {
                self.boot_screen.update(BootScreenMessage::Tick, now);
                Vec::new()
            }
            Message::KeyPressed(key) => self.press_key(key, now),
            Message::PasswordRequestsListed(listed) => self.follow_requests(listed, now),
            Message::TerminalActivated(active) => self.switch_terminal(active),
            Message::OriginRead(origin) => {
                self.boot_origin = origin;
                Vec::new()
            }
            Message::ShellQueryAnswered(ShellStart::Starting) => {
                info!("a shell is starting, leaving the failures above it");
                self.handover_state.settle_for_shell(now);
                self.finish_when_settled()
            }
            Message::ShellQueryAnswered(ShellStart::NotStarting) => {
                self.handover_state = Handover::Ended(WatchEnding::ViewerLeft);
                Vec::new()
            }
            Message::DisplayManagerAnswered(display_manager) => {
                self.display_manager_answered(display_manager)
            }
            Message::Terminated => self.terminate(),
            Message::Prompt(prompt_message) => {
                self.password_prompt.update(prompt_message, now);
                Vec::new()
            }
            Message::Console(console_message) => self.console_claim.update(console_message, now),
            Message::Handover(handover_message) => {
                self.handover_state.update(handover_message, now)
            }
        }
    }
}

impl Viewed for BootWatch {
    type View<'view> = ScreenView<'view>;

    fn view(&self, now: Duration) -> ScreenView<'_> {
        let look = ScreenLook {
            resolved_colors: self
                .color_settings
                .resolved(self.console_claim.console_look.console_palette),
            glyph_table: Rc::clone(&self.console_claim.console_look.glyph_table),
        };
        match &self.handover_state {
            Handover::Ended(WatchEnding::ShellTookOver) => {
                ScreenView::ShellSummary(ShellHandoverSummary {
                    boot_jobs: &self.boot_screen.boot_jobs,
                    screen_look: look,
                    drawn_at: now,
                    boot_origin: &self.boot_origin,
                })
            }
            Handover::Watching | Handover::HandingOver { .. }
                if self.console_claim.console_lending != Lending::Lent =>
            {
                ScreenView::Boot(BootView {
                    boot_jobs: &self.boot_screen.boot_jobs,
                    boot_projection: self.boot_screen.boot_projection(),
                    screen_look: look,
                    screen_timing: &self.boot_screen.screen_timing,
                    drawn_at: now,
                    boot_origin: &self.boot_origin,
                    password_prompt: self.password_prompt.view(now),
                })
            }
            Handover::Watching
            | Handover::HandingOver { .. }
            | Handover::SettlingForShell { .. }
            | Handover::Ended(_) => ScreenView::Unchanged,
        }
    }
}

impl BootWatch {
    #[must_use]
    pub fn subscriptions(&self) -> Vec<Subscription> {
        let animating = matches!(
            self.handover_state,
            Handover::Watching | Handover::HandingOver { .. }
        ) && self.console_claim.console_lending != Lending::Lent
            && self.boot_screen.boot_jobs.progress() == BootProgress::InProgress;
        self.password_prompt
            .subscriptions()
            .chain(animating.then_some(Subscription::FrameTicks))
            .chain(self.handover_state.subscriptions())
            .collect()
    }

    fn follow_boot_changes(&mut self, changes: Vec<BootChange>, now: Duration) -> Vec<Command> {
        let origin = match self
            .boot_screen
            .update(BootScreenMessage::Changed(changes), now)
        {
            PhaseChange::Entered(_) => Some(Command::ReadOrigin),
            PhaseChange::Unchanged => None,
        };
        let pending_switch = match self.console_claim.own_terminal_switch() {
            OwnTerminalSwitch::Pending => Some(Command::ActivateOwnTerminal),
            OwnTerminalSwitch::Settled => None,
        };
        self.handover_state.follow_boot(
            &self.boot_screen.boot_jobs,
            &self.boot_screen.screen_timing,
            now,
        );
        origin
            .into_iter()
            .chain(pending_switch)
            .chain([Command::InspectConsole])
            .chain(self.finish_when_settled())
            .collect()
    }

    fn finish_when_settled(&mut self) -> Vec<Command> {
        if matches!(self.handover_state, Handover::SettlingForShell { .. })
            && self.boot_screen.boot_jobs.shell_readiness() == ShellReadiness::Settled
        {
            self.handover_state = Handover::Ended(WatchEnding::ShellTookOver);
            return vec![Command::StayInFront];
        }
        Vec::new()
    }

    fn press_key(&mut self, key: KeyPress, now: Duration) -> Vec<Command> {
        match self
            .password_prompt
            .update(PromptMessage::KeyPressed(key), now)
        {
            PromptAction::Quit => {
                self.handover_state = Handover::Ended(WatchEnding::ViewerLeft);
                Vec::new()
            }
            PromptAction::Submitted {
                request,
                passphrase,
            } => vec![Command::SendAnswer {
                file: request.file,
                answer: PasswordAnswer {
                    socket: request.socket,
                    passphrase,
                },
            }],
            PromptAction::Absorbed => Vec::new(),
        }
    }

    fn follow_requests(&mut self, listed: Vec<PasswordRequest>, now: Duration) -> Vec<Command> {
        if self.watch_scope != Scope::System {
            return Vec::new();
        }
        let foreground_move = self.console_claim.foreground_move(listed.len());
        let prompt_message = match self.console_claim.foreground_state {
            Foreground::Holding | Foreground::Switching => PromptMessage::RequestsListed(listed),
            Foreground::StayingBehind => PromptMessage::RequestsHidden(listed),
        };
        self.password_prompt.update(prompt_message, now);
        match foreground_move {
            ForegroundMove::TakeForeground => vec![Command::TakeForeground],
            ForegroundMove::Stay => Vec::new(),
        }
    }

    fn leave_console_to_another_program(&mut self) -> Vec<Command> {
        info!("another program took the console, leaving it there");
        self.console_claim.foreground_state = Foreground::StayingBehind;
        self.handover_state = Handover::Ended(WatchEnding::BootCompleted);
        vec![Command::StayInFront]
    }

    fn switch_terminal(&mut self, active: u16) -> Vec<Command> {
        if self.console_claim.own_console == OwnConsole::Virtual(active) {
            self.console_claim
                .own_terminal_placed(OwnTerminalPlacement::InFront);
            return Vec::new();
        }
        if self.console_claim.terminal_switched(active) == TerminalSwitch::Ignored {
            return Vec::new();
        }
        match self.handover_state {
            Handover::Watching => vec![Command::AskDisplayManagerState],
            Handover::HandingOver { .. } => self.leave_console_to_another_program(),
            Handover::SettlingForShell { .. } | Handover::Ended(_) => Vec::new(),
        }
    }

    fn display_manager_answered(&mut self, display_manager: DisplayManager) -> Vec<Command> {
        if !matches!(
            self.handover_state,
            Handover::Watching | Handover::HandingOver { .. }
        ) {
            return Vec::new();
        }
        match display_manager {
            DisplayManager::Running => self.leave_console_to_another_program(),
            DisplayManager::NotRunning => {
                self.console_claim.request(Refresh::Repaint);
                vec![Command::ActivateOwnTerminal]
            }
        }
    }

    fn terminate(&mut self) -> Vec<Command> {
        if self.watch_scope == Scope::System
            && self.console_claim.foreground_state != Foreground::StayingBehind
            && matches!(self.console_claim.own_console, OwnConsole::Virtual(_))
            && matches!(
                self.handover_state,
                Handover::Watching | Handover::HandingOver { .. }
            )
        {
            return vec![Command::AskShellStarting];
        }
        self.handover_state = Handover::Ended(WatchEnding::ViewerLeft);
        Vec::new()
    }
}
