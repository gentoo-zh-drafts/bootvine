use tracing::info;

use crate::boot_view::console_palette::ConsoleLook;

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

pub struct ConsoleClaim {
    pub own_console: OwnConsole,
    pub foreground: Foreground,
    pub lending: Lending,
    pub look: ConsoleLook,
    pub refresh: Refresh,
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
            foreground,
            lending: match marker {
                MarkerPresence::Present => Lending::Lent,
                MarkerPresence::Absent => Lending::Kept,
            },
            look,
            refresh: Refresh::Steady,
        }
    }

    pub fn request(&mut self, refresh: Refresh) {
        self.refresh = self.refresh.max(refresh);
    }

    #[must_use]
    pub fn own_terminal_switch(&self) -> OwnTerminalSwitch {
        match (self.foreground, self.lending) {
            (Foreground::Switching, Lending::Kept | Lending::Returned) => {
                OwnTerminalSwitch::Pending
            }
            (Foreground::Switching, Lending::Lent)
            | (Foreground::Holding | Foreground::StayingBehind, _) => OwnTerminalSwitch::Settled,
        }
    }

    #[must_use]
    pub fn terminal_switched(&self, active: u16) -> TerminalSwitch {
        match (self.own_console, self.foreground, self.lending) {
            (
                OwnConsole::Virtual(own) | OwnConsole::Hosted(own),
                Foreground::Holding | Foreground::Switching,
                Lending::Kept | Lending::Returned,
            ) if own != active => TerminalSwitch::TakenAway,
            _ => TerminalSwitch::Ignored,
        }
    }

    pub fn own_terminal_placed(&mut self, placement: OwnTerminalPlacement) {
        self.foreground = match (self.foreground, placement) {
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

    pub fn marker_seen(&mut self, marker: MarkerPresence) {
        self.lending = match (marker, self.lending) {
            (MarkerPresence::Present, _) => Lending::Lent,
            (MarkerPresence::Absent, Lending::Lent) => {
                self.request(Refresh::Repaint);
                Lending::Returned
            }
            (MarkerPresence::Absent, kept) => kept,
        };
    }

    #[must_use]
    pub fn inspected(&mut self, kernel: KernelLevel, look: ConsoleLook) -> KernelLevel {
        if self.lending == Lending::Lent {
            return KernelLevel::Untouched;
        }
        if look != self.look {
            self.look = look;
            self.request(Refresh::Repaint);
        }
        if kernel == KernelLevel::Raised {
            self.request(Refresh::Repaint);
        }
        kernel
    }

    #[must_use]
    pub fn foreground_move(&self, prompts_elsewhere: usize) -> ForegroundMove {
        match (self.foreground, self.own_console) {
            (Foreground::StayingBehind, OwnConsole::Virtual(_)) if prompts_elsewhere == 0 => {
                ForegroundMove::TakeForeground
            }
            _ => ForegroundMove::Stay,
        }
    }

    pub fn foreground_taken(&mut self, outcome: ForegroundOutcome) {
        if outcome == ForegroundOutcome::Taken {
            info!("password prompt answered, taking the console back");
            self.foreground = Foreground::Switching;
            self.request(Refresh::Clear);
        }
    }
}
