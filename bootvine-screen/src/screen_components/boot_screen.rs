use std::time::Duration;

use crate::{
    boot_model::{BootChange, BootJobs, Phase},
    boot_view::{BootProjection, project_boot},
    screen_components::component::Component,
    screen_settings::config_file::Timing,
};

const PROJECTION_REFRESH: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub enum BootScreenMessage {
    Changed(Vec<BootChange>),
    Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseChange {
    Entered(Phase),
    Unchanged,
}

pub struct BootScreen {
    pub boot_jobs: BootJobs,
    pub screen_timing: Timing,
    boot_projection: BootProjection,
    projected_at: Duration,
}

impl BootScreen {
    #[must_use]
    pub fn new(tracked: BootJobs, timing: Timing, now: Duration) -> Self {
        let projection = project_boot(&tracked, &timing, now);
        Self {
            boot_jobs: tracked,
            screen_timing: timing,
            boot_projection: projection,
            projected_at: now,
        }
    }

    #[must_use]
    pub fn boot_projection(&self) -> &BootProjection {
        &self.boot_projection
    }

    pub fn project(&mut self, now: Duration) {
        self.boot_projection = project_boot(&self.boot_jobs, &self.screen_timing, now);
        self.projected_at = now;
    }
}

impl Component for BootScreen {
    type Message = BootScreenMessage;
    type Action = PhaseChange;

    #[expect(
        clippy::disallowed_methods,
        reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                  arrive out of order; treating such a projection as fresh keeps the screen up"
    )]
    fn update(&mut self, message: BootScreenMessage, now: Duration) -> PhaseChange {
        match message {
            BootScreenMessage::Changed(changes) => {
                let phase_before = self.boot_jobs.phase;
                changes
                    .into_iter()
                    .for_each(|change| self.boot_jobs.update(change));
                self.project(now);
                if self.boot_jobs.phase == phase_before {
                    PhaseChange::Unchanged
                } else {
                    PhaseChange::Entered(self.boot_jobs.phase)
                }
            }
            BootScreenMessage::Tick => {
                if now.saturating_sub(self.projected_at) >= PROJECTION_REFRESH {
                    self.project(now);
                }
                PhaseChange::Unchanged
            }
        }
    }
}
