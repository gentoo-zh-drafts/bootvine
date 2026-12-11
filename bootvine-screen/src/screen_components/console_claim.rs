use std::time::Duration;

use tracing::info;

use crate::{
    boot_model::ConsolePrompt,
    boot_view::console_palette::ConsoleLook,
    screen_components::{component::Component, screen_application::Command},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refresh {
    Steady,
    Repaint,
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnConsole {
    Virtual(u16),
    Hosted(u16),
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foreground {
    Holding,
    Switching,
    StayingBehind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnTerminalPlacement {
    InFront,
    Behind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lending {
    Lent,
    Kept,
    Returned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerPresence {
    Present,
    Absent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelLevel {
    Quiet,
    Raised,
    Untouched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForegroundOutcome {
    Taken,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalSwitch {
    Ignored,
    TakenAway,
}

#[derive(Clone, Copy, Debug)]
pub enum OwnTerminalSwitch {
    Pending,
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForegroundMove {
    TakeForeground,
    Stay,
}

#[derive(Debug)]
pub enum ConsoleMessage {
    ForegroundTaken(ForegroundOutcome),
    OwnTerminalPlaced(OwnTerminalPlacement),
    ResumeMarker(MarkerPresence),
    Inspected {
        kernel: KernelLevel,
        look: ConsoleLook,
    },
    Overwritten,
    PromptChanged(ConsolePrompt),
    Drawn,
}

pub struct ConsoleClaim {
    pub own_console: OwnConsole,
    pub foreground_state: Foreground,
    pub console_lending: Lending,
    pub console_look: ConsoleLook,
    pub pending_refresh: Refresh,
}

impl Component for ConsoleClaim {
    type Message = ConsoleMessage;
    type Action = Vec<Command>;

    fn update(&mut self, message: ConsoleMessage, _now: Duration) -> Vec<Command> {
        match message {
            ConsoleMessage::ForegroundTaken(outcome) => {
                self.foreground_taken(outcome);
                Vec::new()
            }
            ConsoleMessage::OwnTerminalPlaced(placement) => {
                self.own_terminal_placed(placement);
                Vec::new()
            }
            ConsoleMessage::ResumeMarker(marker) => {
                self.marker_seen(marker);
                Vec::new()
            }
            ConsoleMessage::Inspected { kernel, look } => match self.inspected(kernel, look) {
                KernelLevel::Raised => vec![Command::QuietKernel],
                KernelLevel::Quiet | KernelLevel::Untouched => Vec::new(),
            },
            ConsoleMessage::Overwritten => {
                self.request(Refresh::Repaint);
                Vec::new()
            }
            ConsoleMessage::PromptChanged(prompt) => self.follow_console_prompt(prompt),
            ConsoleMessage::Drawn => {
                self.pending_refresh = Refresh::Steady;
                Vec::new()
            }
        }
    }
}

impl ConsoleClaim {
    #[must_use]
    pub fn new(
        own_console: OwnConsole,
        foreground: Foreground,
        marker: MarkerPresence,
        look: ConsoleLook,
    ) -> Self {
        Self {
            own_console,
            foreground_state: foreground,
            console_lending: match marker {
                MarkerPresence::Present => Lending::Lent,
                MarkerPresence::Absent => Lending::Kept,
            },
            console_look: look,
            pending_refresh: Refresh::Steady,
        }
    }

    fn follow_console_prompt(&mut self, prompt: ConsolePrompt) -> Vec<Command> {
        match prompt {
            ConsolePrompt::Showing if self.foreground_state != Foreground::StayingBehind => {
                info!("another program is prompting on the console, stepping aside");
                self.foreground_state = Foreground::StayingBehind;
                vec![Command::StepAside]
            }
            ConsolePrompt::Absent if self.foreground_move(0) == ForegroundMove::TakeForeground => {
                vec![Command::TakeForeground]
            }
            ConsolePrompt::Showing | ConsolePrompt::Absent => Vec::new(),
        }
    }

    pub fn request(&mut self, refresh: Refresh) {
        self.pending_refresh = self.pending_refresh.max(refresh);
    }

    #[must_use]
    pub fn own_terminal_switch(&self) -> OwnTerminalSwitch {
        match (self.foreground_state, self.console_lending) {
            (Foreground::Switching, Lending::Kept | Lending::Returned) => {
                OwnTerminalSwitch::Pending
            }
            (Foreground::Switching, Lending::Lent)
            | (Foreground::Holding | Foreground::StayingBehind, _) => OwnTerminalSwitch::Settled,
        }
    }

    #[must_use]
    pub fn terminal_switched(&self, active: u16) -> TerminalSwitch {
        match (
            self.own_console,
            self.foreground_state,
            self.console_lending,
        ) {
            (
                OwnConsole::Virtual(own) | OwnConsole::Hosted(own),
                Foreground::Holding | Foreground::Switching,
                Lending::Kept | Lending::Returned,
            ) if own != active => TerminalSwitch::TakenAway,
            _ => TerminalSwitch::Ignored,
        }
    }

    pub fn own_terminal_placed(&mut self, placement: OwnTerminalPlacement) {
        self.foreground_state = match (self.foreground_state, placement) {
            (Foreground::StayingBehind, _) => Foreground::StayingBehind,
            (Foreground::Switching, OwnTerminalPlacement::InFront) => {
                info!("the kernel switched to the own console");
                Foreground::Holding
            }
            (Foreground::Holding, OwnTerminalPlacement::Behind) => {
                info!("the switch to the own console is still pending, asking again");
                Foreground::Switching
            }
            (_, OwnTerminalPlacement::InFront) => Foreground::Holding,
            (_, OwnTerminalPlacement::Behind) => Foreground::Switching,
        };
    }

    fn marker_seen(&mut self, marker: MarkerPresence) {
        self.console_lending = match (marker, self.console_lending) {
            (MarkerPresence::Present, _) => Lending::Lent,
            (MarkerPresence::Absent, Lending::Lent) => {
                self.request(Refresh::Repaint);
                Lending::Returned
            }
            (MarkerPresence::Absent, kept) => kept,
        };
    }

    fn inspected(&mut self, kernel: KernelLevel, look: ConsoleLook) -> KernelLevel {
        if self.console_lending == Lending::Lent {
            return KernelLevel::Untouched;
        }
        if look != self.console_look {
            self.console_look = look;
            self.request(Refresh::Repaint);
        }
        if kernel == KernelLevel::Raised {
            self.request(Refresh::Repaint);
        }
        kernel
    }

    #[must_use]
    pub fn foreground_move(&self, prompts_elsewhere: usize) -> ForegroundMove {
        match (self.foreground_state, self.own_console) {
            (Foreground::StayingBehind, OwnConsole::Virtual(_)) if prompts_elsewhere == 0 => {
                ForegroundMove::TakeForeground
            }
            _ => ForegroundMove::Stay,
        }
    }

    fn foreground_taken(&mut self, outcome: ForegroundOutcome) {
        if outcome == ForegroundOutcome::Taken {
            info!("password prompt answered, taking the console back");
            self.foreground_state = Foreground::Switching;
            self.request(Refresh::Clear);
        }
    }
}
