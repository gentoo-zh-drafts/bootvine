use bootvine_screen::boot_model::Phase;
use bootvine_systemd_link::{
    BootvineRun, JournalReadError, LoggedVersion, this_boot_bootvine_runs,
};

use super::{
    InitrdSetup, RUNNING_VERSION,
    health_findings::{HealthFinding, InitrdRun},
};

enum BootvineInBoot {
    NotRun,
    AfterInitrdOnly,
    InInitrd(LoggedVersion),
}

impl From<Vec<BootvineRun>> for BootvineInBoot {
    fn from(bootvine_runs: Vec<BootvineRun>) -> Self {
        if bootvine_runs.is_empty() {
            return Self::NotRun;
        }
        bootvine_runs
            .into_iter()
            .find(|bootvine_run| bootvine_run.phase == Phase::Initrd)
            .map_or(Self::AfterInitrdOnly, |initrd_run| {
                Self::InInitrd(initrd_run.version)
            })
    }
}

pub(super) fn initrd_run_finding(
    initrd_setup: InitrdSetup,
) -> Result<HealthFinding, JournalReadError> {
    Ok(HealthFinding::InitrdRun(
        match (
            BootvineInBoot::from(this_boot_bootvine_runs()?),
            initrd_setup,
        ) {
            (BootvineInBoot::InInitrd(LoggedVersion::Logged(logged_version)), _)
                if logged_version == RUNNING_VERSION =>
            {
                InitrdRun::RanRunningVersion
            }
            (BootvineInBoot::InInitrd(LoggedVersion::Logged(logged_version)), _) => {
                InitrdRun::RanOtherVersion { logged_version }
            }
            (BootvineInBoot::InInitrd(LoggedVersion::Unlogged), _) => InitrdRun::RanUnloggedVersion,
            (BootvineInBoot::AfterInitrdOnly, InitrdSetup::Prepared) => {
                InitrdRun::PreparedButNotRun
            }
            (BootvineInBoot::AfterInitrdOnly, InitrdSetup::Unprepared) => {
                InitrdRun::RanAfterInitrdOnly
            }
            (BootvineInBoot::NotRun, _) => InitrdRun::NotRun,
        },
    ))
}
