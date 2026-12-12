use std::{
    fmt::{self, Formatter},
    path::PathBuf,
};

use bootvine_service_manager::init_system_install::{
    HealthVerdict, INSTALL_GUIDE, ISSUE_TRACKER, InitramfsGenerator, REBUILD_INITRAMFS,
    write_health_report,
};

pub use super::mkinitcpio_hooks::HookPlacement;
use super::mkinitcpio_hooks::{BOOTVINE_HOOK, MKINITCPIO_CONFIG, SYSTEMD_HOOK};

pub enum InitramfsHook {
    HookFilesMissing(InitramfsGenerator),
    DracutModuleInstalled,
    MkinitcpioHooks(HookPlacement),
}

pub enum UnitFileState {
    NotInstalled,
    MatchingRunningVersion,
    Differing { fragment_path: PathBuf },
}

pub struct UnitFileFinding {
    pub(super) unit_name: &'static str,
    pub(super) running_version: &'static str,
    pub(super) unit_file: UnitFileState,
}

pub enum UnitEnablement {
    Enabled { reported_state: String },
    NotEnabled { reported_state: String },
}

pub struct UnitEnabledFinding {
    pub(super) unit_name: &'static str,
    pub(super) enablement: UnitEnablement,
}

pub enum InitrdRun {
    RanRunningVersion,
    RanOtherVersion { logged_version: String },
    RanUnloggedVersion,
    PreparedButNotRun,
    RanAfterInitrdOnly,
    NotRun,
}

pub struct InitrdRunFinding {
    pub(super) running_version: &'static str,
    pub(super) initrd_run: InitrdRun,
}

pub enum InitramfsConsole {
    WithoutBootvine,
    ConsoleUnitsOrdered,
    ConsoleUnitsBlocked { blocked_units: Vec<String> },
}

pub enum SystemdHealthFinding {
    InitramfsHook(InitramfsHook),
    UnitFile(UnitFileFinding),
    UnitEnabled(UnitEnabledFinding),
    InitrdRun(InitrdRunFinding),
    InitramfsConsole(InitramfsConsole),
}

impl InitramfsHook {
    fn verdict(&self) -> HealthVerdict {
        match self {
            Self::DracutModuleInstalled | Self::MkinitcpioHooks(HookPlacement::AfterSystemd) => {
                HealthVerdict::Healthy
            }
            Self::HookFilesMissing(_) | Self::MkinitcpioHooks(HookPlacement::Absent) => {
                HealthVerdict::Advice
            }
            Self::MkinitcpioHooks(HookPlacement::BeforeSystemd | HookPlacement::WithoutSystemd) => {
                HealthVerdict::Unhealthy
            }
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::HookFilesMissing(generator) => write!(
                formatter,
                "{} is installed without bootvine's hook, so the initrd is not shown",
                generator.command()
            ),
            Self::DracutModuleInstalled => write!(formatter, "dracut has bootvine's module"),
            Self::MkinitcpioHooks(HookPlacement::AfterSystemd) => {
                write!(formatter, "HOOKS has {BOOTVINE_HOOK} after {SYSTEMD_HOOK}")
            }
            Self::MkinitcpioHooks(HookPlacement::Absent) => write!(
                formatter,
                "HOOKS has no {BOOTVINE_HOOK}, so the initrd is not shown"
            ),
            Self::MkinitcpioHooks(HookPlacement::BeforeSystemd) => {
                write!(formatter, "HOOKS has {BOOTVINE_HOOK} before {SYSTEMD_HOOK}")
            }
            Self::MkinitcpioHooks(HookPlacement::WithoutSystemd) => write!(
                formatter,
                "HOOKS has {BOOTVINE_HOOK} but no {SYSTEMD_HOOK} hook"
            ),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::HookFilesMissing(_) => {
                write!(formatter, "add the hook as described in {INSTALL_GUIDE}")
            }
            Self::MkinitcpioHooks(HookPlacement::Absent) => write!(
                formatter,
                "add {BOOTVINE_HOOK} after {SYSTEMD_HOOK} in HOOKS in {MKINITCPIO_CONFIG}, then \
                 run mkinitcpio -P"
            ),
            Self::MkinitcpioHooks(HookPlacement::BeforeSystemd) => write!(
                formatter,
                "move {BOOTVINE_HOOK} after {SYSTEMD_HOOK} in HOOKS, then run mkinitcpio -P"
            ),
            Self::MkinitcpioHooks(HookPlacement::WithoutSystemd) => write!(
                formatter,
                "bootvine needs a systemd initramfs: use the {SYSTEMD_HOOK} hook, or remove \
                 {BOOTVINE_HOOK}"
            ),
            Self::DracutModuleInstalled | Self::MkinitcpioHooks(HookPlacement::AfterSystemd) => {
                Ok(())
            }
        }
    }
}

impl UnitFileFinding {
    fn verdict(&self) -> HealthVerdict {
        match self.unit_file {
            UnitFileState::MatchingRunningVersion => HealthVerdict::Healthy,
            UnitFileState::NotInstalled | UnitFileState::Differing { .. } => {
                HealthVerdict::Unhealthy
            }
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let unit_name = self.unit_name;
        let running_version = self.running_version;
        match &self.unit_file {
            UnitFileState::NotInstalled => write!(formatter, "{unit_name} is not installed"),
            UnitFileState::MatchingRunningVersion => {
                write!(formatter, "{unit_name} matches bootvine {running_version}")
            }
            UnitFileState::Differing { fragment_path } => write!(
                formatter,
                "{} differs from the {unit_name} of bootvine {running_version}",
                fragment_path.display()
            ),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.unit_file {
            UnitFileState::NotInstalled => {
                write!(
                    formatter,
                    "install bootvine as described in {INSTALL_GUIDE}"
                )
            }
            UnitFileState::Differing { .. } => write!(
                formatter,
                "reinstall the units with `bootvine install` or by updating the package, then run \
                 `systemctl daemon-reload`"
            ),
            UnitFileState::MatchingRunningVersion => Ok(()),
        }
    }
}

impl UnitEnabledFinding {
    fn verdict(&self) -> HealthVerdict {
        match self.enablement {
            UnitEnablement::Enabled { .. } => HealthVerdict::Healthy,
            UnitEnablement::NotEnabled { .. } => HealthVerdict::Unhealthy,
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (UnitEnablement::Enabled { reported_state }
        | UnitEnablement::NotEnabled { reported_state }) = &self.enablement;
        write!(formatter, "{} is {reported_state}", self.unit_name)
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.enablement {
            UnitEnablement::NotEnabled { .. } => {
                write!(formatter, "systemctl enable {}", self.unit_name)
            }
            UnitEnablement::Enabled { .. } => Ok(()),
        }
    }
}

impl InitrdRunFinding {
    fn verdict(&self) -> HealthVerdict {
        match &self.initrd_run {
            InitrdRun::RanRunningVersion => HealthVerdict::Healthy,
            InitrdRun::RanAfterInitrdOnly => HealthVerdict::Advice,
            InitrdRun::RanOtherVersion { .. }
            | InitrdRun::RanUnloggedVersion
            | InitrdRun::PreparedButNotRun
            | InitrdRun::NotRun => HealthVerdict::Unhealthy,
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let running_version = self.running_version;
        match &self.initrd_run {
            InitrdRun::RanRunningVersion => write!(
                formatter,
                "this boot's initrd ran bootvine {running_version}"
            ),
            InitrdRun::RanOtherVersion { logged_version } => write!(
                formatter,
                "this boot's initrd ran bootvine {logged_version}, not {running_version}"
            ),
            InitrdRun::RanUnloggedVersion => write!(
                formatter,
                "this boot's initrd ran a bootvine older than {running_version}"
            ),
            InitrdRun::PreparedButNotRun => write!(
                formatter,
                "bootvine is set up for the initramfs but did not run in this boot's initrd"
            ),
            InitrdRun::RanAfterInitrdOnly => {
                write!(formatter, "bootvine ran only after the initrd in this boot")
            }
            InitrdRun::NotRun => write!(formatter, "bootvine did not run during this boot"),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match &self.initrd_run {
            InitrdRun::RanOtherVersion { .. }
            | InitrdRun::RanUnloggedVersion
            | InitrdRun::PreparedButNotRun => {
                write!(formatter, "{REBUILD_INITRAMFS}")
            }
            InitrdRun::RanAfterInitrdOnly => write!(
                formatter,
                "to show the boot from the initrd, see {INSTALL_GUIDE}"
            ),
            InitrdRun::NotRun => write!(formatter, "reboot, or read journalctl -b -u bootvine"),
            InitrdRun::RanRunningVersion => Ok(()),
        }
    }
}

impl InitramfsConsole {
    fn verdict(&self) -> HealthVerdict {
        match self {
            Self::ConsoleUnitsOrdered => HealthVerdict::Healthy,
            Self::WithoutBootvine => HealthVerdict::Advice,
            Self::ConsoleUnitsBlocked { .. } => HealthVerdict::Unhealthy,
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WithoutBootvine => write!(formatter, "the initramfs has no bootvine"),
            Self::ConsoleUnitsOrdered => write!(
                formatter,
                "every unit in the initramfs that reads the console runs before bootvine"
            ),
            Self::ConsoleUnitsBlocked { blocked_units } => write!(
                formatter,
                "the initramfs has units that would wait for the console bootvine holds: {}",
                blocked_units.join(", ")
            ),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WithoutBootvine => write!(formatter, "{REBUILD_INITRAMFS}"),
            Self::ConsoleUnitsBlocked { .. } => write!(
                formatter,
                "{REBUILD_INITRAMFS}; if they remain, report them at {ISSUE_TRACKER}"
            ),
            Self::ConsoleUnitsOrdered => Ok(()),
        }
    }
}

impl SystemdHealthFinding {
    #[must_use]
    pub fn verdict(&self) -> HealthVerdict {
        match self {
            Self::InitramfsHook(initramfs_hook) => initramfs_hook.verdict(),
            Self::UnitFile(unit_file) => unit_file.verdict(),
            Self::UnitEnabled(unit_enabled) => unit_enabled.verdict(),
            Self::InitrdRun(initrd_run) => initrd_run.verdict(),
            Self::InitramfsConsole(initramfs_console) => initramfs_console.verdict(),
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InitramfsHook(initramfs_hook) => initramfs_hook.write_statement(formatter),
            Self::UnitFile(unit_file) => unit_file.write_statement(formatter),
            Self::UnitEnabled(unit_enabled) => unit_enabled.write_statement(formatter),
            Self::InitrdRun(initrd_run) => initrd_run.write_statement(formatter),
            Self::InitramfsConsole(initramfs_console) => {
                initramfs_console.write_statement(formatter)
            }
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InitramfsHook(initramfs_hook) => initramfs_hook.write_remedy(formatter),
            Self::UnitFile(unit_file) => unit_file.write_remedy(formatter),
            Self::UnitEnabled(unit_enabled) => unit_enabled.write_remedy(formatter),
            Self::InitrdRun(initrd_run) => initrd_run.write_remedy(formatter),
            Self::InitramfsConsole(initramfs_console) => initramfs_console.write_remedy(formatter),
        }
    }
}

impl fmt::Display for SystemdHealthFinding {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_health_report(
            formatter,
            self.verdict(),
            |formatter| self.write_statement(formatter),
            |formatter| self.write_remedy(formatter),
        )
    }
}
