use std::time::Duration;

use tracing::info;

use crate::{
    boot_model::{BootJobs, BootProgress},
    screen_components::{
        component::Component,
        screen_application::{Command, Subscription},
    },
    screen_settings::config_file::Timing,
};

pub const LATE_FAILURES_PATIENCE: Duration = Duration::from_millis(1200);

#[derive(Debug)]
pub enum WatchEnding {
    BootCompleted,
    ViewerLeft,
    ShellTookOver,
}

#[derive(Debug)]
pub enum Handover {
    Watching,
    HandingOver { deadline: Duration },
    SettlingForShell { deadline: Duration },
    Ended(WatchEnding),
}

#[derive(Debug)]
pub enum HandoverMessage {
    DeadlinePassed,
    BootSourceEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellStart {
    Starting,
    NotStarting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusRelease {
    AtShutdown,
    Immediately,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayManager {
    Running,
    NotRunning,
}

impl Component for Handover {
    type Message = HandoverMessage;
    type Action = Vec<Command>;

    fn update(&mut self, message: HandoverMessage, now: Duration) -> Vec<Command> {
        match message {
            HandoverMessage::BootSourceEnded => {
                *self = Self::Ended(WatchEnding::BootCompleted);
                Vec::new()
            }
            HandoverMessage::DeadlinePassed => self.deadline_passed(now),
        }
    }
}

impl Handover {
    fn deadline_passed(&mut self, now: Duration) -> Vec<Command> {
        if self.deadline().is_none_or(|deadline| now < deadline) {
            return Vec::new();
        }
        match self {
            Self::HandingOver { .. } => {
                info!("nothing took the console, switching back");
                *self = Self::Ended(WatchEnding::BootCompleted);
                Vec::new()
            }
            Self::SettlingForShell { .. } => {
                *self = Self::Ended(WatchEnding::ShellTookOver);
                vec![Command::StayInFront]
            }
            Self::Watching | Self::Ended(_) => Vec::new(),
        }
    }

    pub fn subscriptions(&self) -> impl Iterator<Item = Subscription> + use<> {
        self.deadline().map(Subscription::DeadlineAt).into_iter()
    }

    #[must_use]
    pub fn deadline(&self) -> Option<Duration> {
        match self {
            Self::HandingOver { deadline } | Self::SettlingForShell { deadline } => Some(*deadline),
            Self::Watching | Self::Ended(_) => None,
        }
    }

    pub fn follow_boot(&mut self, boot: &BootJobs, timing: &Timing, now: Duration) {
        if !matches!(self, Self::Watching) {
            return;
        }
        let (reached, wait) = if let Some(display_manager) = boot.started_display_manager() {
            (display_manager, timing.wait_for_display_manager)
        } else if boot.progress() == BootProgress::Finished {
            (
                boot.root.unit().unwrap_or("boot"),
                timing.keep_final_frame_for,
            )
        } else {
            return;
        };
        info!(unit = reached, "reached, handing the console over");
        *self = Self::HandingOver {
            deadline: now + wait,
        };
    }

    pub fn settle_for_shell(&mut self, now: Duration) {
        *self = Self::SettlingForShell {
            deadline: now + LATE_FAILURES_PATIENCE,
        };
    }
}
