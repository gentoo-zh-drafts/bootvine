use bootvine_screen::boot_model::Phase;

use super::{
    InitrdSetup,
    health_findings::{InitrdRun, InitrdRunFinding, SystemdHealthFinding},
};
use crate::{
    bootvine_runs::{BootvineRun, LoggedVersion, this_boot_bootvine_runs},
    journal_tail::JournalReadError,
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
    running_version: &'static str,
) -> Result<SystemdHealthFinding, JournalReadError> {
    let initrd_run = match (
        BootvineInBoot::from(this_boot_bootvine_runs()?),
        initrd_setup,
    ) {
        (BootvineInBoot::InInitrd(LoggedVersion::Logged(logged_version)), _)
            if logged_version == running_version =>
        {
            InitrdRun::RanRunningVersion
        }
        (BootvineInBoot::InInitrd(LoggedVersion::Logged(logged_version)), _) => {
            InitrdRun::RanOtherVersion { logged_version }
        }
        (BootvineInBoot::InInitrd(LoggedVersion::Unlogged), _) => InitrdRun::RanUnloggedVersion,
        (BootvineInBoot::AfterInitrdOnly, InitrdSetup::Prepared) => InitrdRun::PreparedButNotRun,
        (BootvineInBoot::AfterInitrdOnly, InitrdSetup::Unprepared) => InitrdRun::RanAfterInitrdOnly,
        (BootvineInBoot::NotRun, _) => InitrdRun::NotRun,
    };
    Ok(SystemdHealthFinding::InitrdRun(InitrdRunFinding {
        running_version,
        initrd_run,
    }))
}
