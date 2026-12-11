use std::{
    fmt::{self, Formatter},
    path::PathBuf,
};

use super::{
    CONFIG_PATH, INSTALL_GUIDE, ISSUE_TRACKER, InitramfsTool, REBUILD_INITRAMFS, RUNNING_VERSION,
    mkinitcpio_hooks::{BOOTVINE_HOOK, HookPlacement, MKINITCPIO_CONFIG, SYSTEMD_HOOK},
};
use crate::{
    config_reading::ConfigError,
    system_install::install_files::{OPENRC_RUNLEVEL, OPENRC_SCRIPT, OPENRC_SERVICE},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HealthVerdict {
    Healthy,
    Advice,
    Unhealthy,
}

trait Assessed {
    fn verdict(&self) -> HealthVerdict;
    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result;
    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result;
}

pub(super) enum ConfigFileHealth {
    Valid,
    Missing,
    Invalid { config_error: ConfigError },
}

pub(super) enum InitramfsHook {
    HookFilesMissing(InitramfsTool),
    DracutModuleInstalled,
    MkinitcpioHooks(HookPlacement),
}

pub(super) enum UnitFileState {
    NotInstalled,
    MatchingRunningVersion,
    Differing { fragment_path: PathBuf },
}

pub(super) struct UnitFileFinding {
    pub(super) unit_name: &'static str,
    pub(super) unit_file: UnitFileState,
}

pub(super) enum UnitEnablement {
    Enabled { reported_state: String },
    NotEnabled { reported_state: String },
}

pub(super) struct UnitEnabledFinding {
    pub(super) unit_name: &'static str,
    pub(super) enablement: UnitEnablement,
}

pub(super) enum InitrdRun {
    #[cfg(feature = "systemd")]
    RanRunningVersion,
    #[cfg(feature = "systemd")]
    RanOtherVersion { logged_version: String },
    #[cfg(feature = "systemd")]
    RanUnloggedVersion,
    #[cfg(feature = "systemd")]
    PreparedButNotRun,
    #[cfg(feature = "systemd")]
    RanAfterInitrdOnly,
    #[cfg(feature = "systemd")]
    NotRun,
    #[cfg(not(feature = "systemd"))]
    JournalUnsupported,
}

pub(super) enum InitramfsConsole {
    WithoutBootvine,
    ConsoleUnitsOrdered,
    ConsoleUnitsBlocked { blocked_units: Vec<String> },
}

pub(super) enum FilePresence {
    Present,
    Absent,
}

pub(super) enum OpenrcInstallation {
    Script(FilePresence),
    Runlevel(FilePresence),
}

pub(super) enum HealthFinding {
    ConfigFile(ConfigFileHealth),
    InitramfsHook(InitramfsHook),
    UnitFile(UnitFileFinding),
    UnitEnabled(UnitEnabledFinding),
    InitrdRun(InitrdRun),
    InitramfsConsole(InitramfsConsole),
    OpenrcInstallation(OpenrcInstallation),
}

pub enum OverallHealth {
    Healthy,
    Unhealthy,
}

impl Assessed for ConfigFileHealth {
    fn verdict(&self) -> HealthVerdict {
        match self {
            Self::Valid | Self::Missing => HealthVerdict::Healthy,
            Self::Invalid { .. } => HealthVerdict::Unhealthy,
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Valid => write!(formatter, "{CONFIG_PATH} is valid"),
            Self::Missing => write!(formatter, "no {CONFIG_PATH}, using the defaults"),
            Self::Invalid { config_error } => write!(formatter, "{CONFIG_PATH}: {config_error}"),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "fix the file; `bootvine defaults` prints every key with its default"
        )
    }
}

impl Assessed for InitramfsHook {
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
            Self::HookFilesMissing(initramfs_tool) => write!(
                formatter,
                "{} is installed without bootvine's hook, so the initrd is not shown",
                initramfs_tool.command()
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

impl Assessed for UnitFileFinding {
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
        match &self.unit_file {
            UnitFileState::NotInstalled => write!(formatter, "{unit_name} is not installed"),
            UnitFileState::MatchingRunningVersion => {
                write!(formatter, "{unit_name} matches bootvine {RUNNING_VERSION}")
            }
            UnitFileState::Differing { fragment_path } => write!(
                formatter,
                "{} differs from the {unit_name} of bootvine {RUNNING_VERSION}",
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

impl Assessed for UnitEnabledFinding {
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

impl Assessed for InitrdRun {
    fn verdict(&self) -> HealthVerdict {
        match self {
            #[cfg(feature = "systemd")]
            Self::RanRunningVersion => HealthVerdict::Healthy,
            #[cfg(feature = "systemd")]
            Self::RanAfterInitrdOnly => HealthVerdict::Advice,
            #[cfg(not(feature = "systemd"))]
            Self::JournalUnsupported => HealthVerdict::Advice,
            #[cfg(feature = "systemd")]
            Self::RanOtherVersion { .. }
            | Self::RanUnloggedVersion
            | Self::PreparedButNotRun
            | Self::NotRun => HealthVerdict::Unhealthy,
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(feature = "systemd")]
            Self::RanRunningVersion => write!(
                formatter,
                "this boot's initrd ran bootvine {RUNNING_VERSION}"
            ),
            #[cfg(feature = "systemd")]
            Self::RanOtherVersion { logged_version } => write!(
                formatter,
                "this boot's initrd ran bootvine {logged_version}, not {RUNNING_VERSION}"
            ),
            #[cfg(feature = "systemd")]
            Self::RanUnloggedVersion => write!(
                formatter,
                "this boot's initrd ran a bootvine older than {RUNNING_VERSION}"
            ),
            #[cfg(feature = "systemd")]
            Self::PreparedButNotRun => write!(
                formatter,
                "bootvine is set up for the initramfs but did not run in this boot's initrd"
            ),
            #[cfg(feature = "systemd")]
            Self::RanAfterInitrdOnly => {
                write!(formatter, "bootvine ran only after the initrd in this boot")
            }
            #[cfg(feature = "systemd")]
            Self::NotRun => write!(formatter, "bootvine did not run during this boot"),
            #[cfg(not(feature = "systemd"))]
            Self::JournalUnsupported => write!(
                formatter,
                "this bootvine was built without systemd support, so it cannot read the journal"
            ),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(feature = "systemd")]
            Self::RanOtherVersion { .. } | Self::RanUnloggedVersion | Self::PreparedButNotRun => {
                write!(formatter, "{REBUILD_INITRAMFS}")
            }
            #[cfg(feature = "systemd")]
            Self::RanAfterInitrdOnly => write!(
                formatter,
                "to show the boot from the initrd, see {INSTALL_GUIDE}"
            ),
            #[cfg(feature = "systemd")]
            Self::NotRun => write!(formatter, "reboot, or read journalctl -b -u bootvine"),
            #[cfg(feature = "systemd")]
            Self::RanRunningVersion => Ok(()),
            #[cfg(not(feature = "systemd"))]
            Self::JournalUnsupported => write!(formatter, "build it with the systemd feature"),
        }
    }
}

impl Assessed for InitramfsConsole {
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

impl Assessed for OpenrcInstallation {
    fn verdict(&self) -> HealthVerdict {
        match self {
            Self::Script(FilePresence::Present) | Self::Runlevel(FilePresence::Present) => {
                HealthVerdict::Healthy
            }
            Self::Script(FilePresence::Absent) | Self::Runlevel(FilePresence::Absent) => {
                HealthVerdict::Unhealthy
            }
        }
    }

    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Script(FilePresence::Present) => {
                write!(formatter, "{} is installed", OPENRC_SCRIPT.name)
            }
            Self::Script(FilePresence::Absent) => {
                write!(formatter, "{} is not installed", OPENRC_SCRIPT.name)
            }
            Self::Runlevel(FilePresence::Present) => write!(
                formatter,
                "{OPENRC_SERVICE} is in the {OPENRC_RUNLEVEL} runlevel"
            ),
            Self::Runlevel(FilePresence::Absent) => write!(
                formatter,
                "{OPENRC_SERVICE} is not in the {OPENRC_RUNLEVEL} runlevel"
            ),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Script(_) => {
                write!(
                    formatter,
                    "install bootvine as described in {INSTALL_GUIDE}"
                )
            }
            Self::Runlevel(_) => {
                write!(
                    formatter,
                    "rc-update add {OPENRC_SERVICE} {OPENRC_RUNLEVEL}"
                )
            }
        }
    }
}

impl HealthFinding {
    fn assessed(&self) -> &dyn Assessed {
        match self {
            Self::ConfigFile(config_file) => config_file,
            Self::InitramfsHook(initramfs_hook) => initramfs_hook,
            Self::UnitFile(unit_file) => unit_file,
            Self::UnitEnabled(unit_enabled) => unit_enabled,
            Self::InitrdRun(initrd_run) => initrd_run,
            Self::InitramfsConsole(initramfs_console) => initramfs_console,
            Self::OpenrcInstallation(openrc_installation) => openrc_installation,
        }
    }
}

impl fmt::Display for HealthFinding {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let assessed = self.assessed();
        let verdict = assessed.verdict();
        let mark = match verdict {
            HealthVerdict::Healthy => "✓",
            HealthVerdict::Advice => "•",
            HealthVerdict::Unhealthy => "✗",
        };
        write!(formatter, "{mark} ")?;
        assessed.write_statement(formatter)?;
        match verdict {
            HealthVerdict::Healthy => Ok(()),
            HealthVerdict::Advice | HealthVerdict::Unhealthy => {
                write!(formatter, "\n    → ")?;
                assessed.write_remedy(formatter)
            }
        }
    }
}

impl From<&[HealthFinding]> for OverallHealth {
    fn from(findings: &[HealthFinding]) -> Self {
        if findings
            .iter()
            .any(|finding| finding.assessed().verdict() == HealthVerdict::Unhealthy)
        {
            Self::Unhealthy
        } else {
            Self::Healthy
        }
    }
}
