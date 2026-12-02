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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
                OwnConsole::Virtual(own),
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

    pub fn reclaimed(&mut self) {
        self.request(Refresh::Repaint);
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

    pub fn release(&mut self) {
        self.foreground = Foreground::StayingBehind;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding_console() -> ConsoleClaim {
        ConsoleClaim::new(
            OwnConsole::Virtual(12),
            Foreground::Holding,
            MarkerPresence::Absent,
            ConsoleLook::default(),
        )
    }

    #[test]
    fn another_terminal_in_front_counts_only_while_holding_and_kept() {
        let mut console = holding_console();
        assert_eq!(console.terminal_switched(12), TerminalSwitch::Ignored);
        assert_eq!(console.terminal_switched(1), TerminalSwitch::TakenAway);
        console.marker_seen(MarkerPresence::Present);
        assert_eq!(console.terminal_switched(1), TerminalSwitch::Ignored);
        console.marker_seen(MarkerPresence::Absent);
        console.release();
        assert_eq!(console.terminal_switched(1), TerminalSwitch::Ignored);
    }

    #[test]
    fn the_console_is_repainted_only_after_it_was_lent_for_resume() {
        let mut console = holding_console();
        console.marker_seen(MarkerPresence::Present);
        assert_eq!(console.lending, Lending::Lent);
        assert_eq!(console.refresh, Refresh::Steady);
        console.marker_seen(MarkerPresence::Absent);
        assert_eq!(console.lending, Lending::Returned);
        assert_eq!(console.refresh, Refresh::Repaint);
    }

    #[test]
    fn a_raised_kernel_level_is_left_alone_while_the_console_is_lent() {
        let mut console = holding_console();
        console.marker_seen(MarkerPresence::Present);
        assert_eq!(
            console.inspected(KernelLevel::Raised, ConsoleLook::default()),
            KernelLevel::Untouched
        );
        console.marker_seen(MarkerPresence::Absent);
        console.refresh = Refresh::Steady;
        assert_eq!(
            console.inspected(KernelLevel::Raised, ConsoleLook::default()),
            KernelLevel::Raised
        );
        assert_eq!(console.refresh, Refresh::Repaint);
    }

    #[test]
    fn coming_forward_after_another_agents_prompt_clears_the_screen() {
        let mut console = holding_console();
        console.release();
        assert_eq!(console.foreground_move(1), ForegroundMove::Stay);
        assert_eq!(console.foreground_move(0), ForegroundMove::TakeForeground);
        console.foreground_taken(ForegroundOutcome::Taken);
        assert_ne!(console.foreground, Foreground::StayingBehind);
        assert_eq!(console.own_terminal_switch(), OwnTerminalSwitch::Pending);
        assert_eq!(console.refresh, Refresh::Clear);
    }

    #[test]
    fn a_pending_switch_lasts_until_the_own_terminal_is_in_front() {
        let mut console = holding_console();
        console.own_terminal_placed(OwnTerminalPlacement::Behind);
        assert_eq!(console.own_terminal_switch(), OwnTerminalSwitch::Pending);
        assert_eq!(console.terminal_switched(2), TerminalSwitch::TakenAway);
        console.marker_seen(MarkerPresence::Present);
        assert_eq!(console.own_terminal_switch(), OwnTerminalSwitch::Settled);
        console.marker_seen(MarkerPresence::Absent);
        assert_eq!(console.own_terminal_switch(), OwnTerminalSwitch::Pending);
        console.own_terminal_placed(OwnTerminalPlacement::InFront);
        assert_eq!(console.own_terminal_switch(), OwnTerminalSwitch::Settled);
        assert_ne!(console.foreground, Foreground::StayingBehind);
    }

    #[test]
    fn a_console_left_behind_stays_behind_whatever_the_placement() {
        let mut console = holding_console();
        console.release();
        console.own_terminal_placed(OwnTerminalPlacement::Behind);
        assert_eq!(console.own_terminal_switch(), OwnTerminalSwitch::Settled);
        console.own_terminal_placed(OwnTerminalPlacement::InFront);
        assert_eq!(console.foreground, Foreground::StayingBehind);
    }
}
