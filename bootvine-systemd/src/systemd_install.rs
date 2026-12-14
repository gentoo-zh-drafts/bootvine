mod boot_runs;
pub mod health_findings;
mod initramfs_console;
mod installed_units;
mod mkinitcpio_hooks;

use std::{
    env,
    fmt::{self, Display, Formatter},
    fs, io,
    iter::once,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Output},
    string::FromUtf8Error,
};

use bootvine_service_manager::{
    init_system_install::{InitramfsGenerator, PackagedFile},
    install_error::InstallError,
};

pub use self::health_findings::SystemdHealthFinding;
use self::{
    boot_runs::initrd_run_finding,
    health_findings::InitramfsHook,
    initramfs_console::initramfs_console_finding,
    installed_units::{enabled_unit_finding, installed_unit_finding},
    mkinitcpio_hooks::mkinitcpio_hook_check,
};
use crate::journal_tail::JournalReadError;

pub(crate) const PACKAGED_BINARY_PATH: &str = "/usr/bin/bootvine";
const DRACUT_MODULE_DIR: &str = "/usr/lib/dracut/modules.d/90bootvine";
const DRACUT_CONF: &str = "/etc/dracut.conf.d/bootvine.conf";
const MKINITCPIO_HOOK: &str = "/usr/lib/initcpio/install/sd-bootvine";
const RESUME_DROP_IN_DIR: &str = "systemd-hibernate-resume.service.d";

pub(crate) struct PackagedUnit {
    pub(crate) name: &'static str,
    pub(crate) contents: &'static str,
}

pub(crate) const PACKAGED_UNITS: [PackagedUnit; 2] = [
    PackagedUnit {
        name: "bootvine.service",
        contents: include_str!("../system-files/systemd/bootvine.service"),
    },
    PackagedUnit {
        name: "bootvine-shutdown.service",
        contents: include_str!("../system-files/systemd/bootvine-shutdown.service"),
    },
];

const RESUME_DROP_IN: PackagedUnit = PackagedUnit {
    name: "systemd-hibernate-resume.service.d/bootvine.conf",
    contents: include_str!(
        "../system-files/systemd/systemd-hibernate-resume.service.d/bootvine.conf"
    ),
};

const DRACUT_MODULE_SETUP: &str = include_str!("../system-files/dracut/90bootvine/module-setup.sh");
const DRACUT_CONF_CONTENTS: &str = include_str!("../system-files/dracut/bootvine.conf");
const MKINITCPIO_INSTALL_HOOK: &str =
    include_str!("../system-files/mkinitcpio/install/sd-bootvine");

#[derive(Clone, Copy, Debug)]
pub enum SystemdProgram {
    Systemctl,
    Lsinitrd,
}

impl SystemdProgram {
    const fn executable(self) -> &'static str {
        match self {
            Self::Systemctl => "systemctl",
            Self::Lsinitrd => "lsinitrd",
        }
    }
}

impl Display for SystemdProgram {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.executable())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SystemdInstallError {
    #[error("{}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    #[error("could not run {program}: {source}")]
    Spawn {
        program: SystemdProgram,
        source: io::Error,
    },
    #[error("{program} failed: {status}")]
    Failed {
        program: SystemdProgram,
        status: ExitStatus,
    },
    #[error("{program} printed text that is not UTF-8: {source}")]
    UnreadableOutput {
        program: SystemdProgram,
        source: FromUtf8Error,
    },
    #[error("reading this boot's journal: {0}")]
    Journal(#[from] JournalReadError),
    #[error(transparent)]
    InstallStep(#[from] InstallError),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InitrdSetup {
    Prepared,
    Unprepared,
}

struct InitrdHookCheck {
    finding: SystemdHealthFinding,
    initrd_setup: InitrdSetup,
}

enum ToolAvailability {
    OnPath,
    Missing,
}

enum HookFiles {
    Installed,
    Missing,
}

fn run_program(
    program: SystemdProgram,
    configure: impl FnOnce(&mut Command) -> &mut Command,
) -> Result<(), SystemdInstallError> {
    let status = configure(&mut Command::new(program.executable()))
        .status()
        .map_err(|source| SystemdInstallError::Spawn { program, source })?;
    if status.success() {
        Ok(())
    } else {
        Err(SystemdInstallError::Failed { program, status })
    }
}

fn systemctl<'argument>(
    arguments: impl IntoIterator<Item = &'argument str>,
) -> Result<(), SystemdInstallError> {
    run_program(SystemdProgram::Systemctl, |command| command.args(arguments))
}

fn systemctl_output(arguments: &[&str]) -> Result<Output, SystemdInstallError> {
    Command::new(SystemdProgram::Systemctl.executable())
        .args(arguments)
        .output()
        .map_err(|source| SystemdInstallError::Spawn {
            program: SystemdProgram::Systemctl,
            source,
        })
}

fn printed_text(output: Output) -> Result<String, SystemdInstallError> {
    let printed = String::from_utf8(output.stdout).map_err(|source| {
        SystemdInstallError::UnreadableOutput {
            program: SystemdProgram::Systemctl,
            source,
        }
    })?;
    Ok(printed.trim().to_owned())
}

fn read_file(path: &Path) -> Result<String, SystemdInstallError> {
    fs::read_to_string(path).map_err(|source| SystemdInstallError::File {
        path: path.to_owned(),
        source,
    })
}

fn tool_availability(command: &str) -> ToolAvailability {
    let found = env::var_os("PATH").is_some_and(|search_path| {
        env::split_paths(&search_path).any(|directory| directory.join(command).is_file())
    });
    if found {
        ToolAvailability::OnPath
    } else {
        ToolAvailability::Missing
    }
}

fn unit_path(prefix: &Path, unit_name: &str) -> PathBuf {
    prefix.join("lib/systemd/system").join(unit_name)
}

pub(crate) fn packaged_files(prefix: &Path, binary_path: &str) -> Vec<PackagedFile> {
    PACKAGED_UNITS
        .iter()
        .chain(once(&RESUME_DROP_IN))
        .map(|unit| PackagedFile {
            destination: unit_path(prefix, unit.name),
            contents: unit.contents.replace(PACKAGED_BINARY_PATH, binary_path),
            mode: 0o644,
        })
        .collect()
}

pub(crate) fn packaged_directories(prefix: &Path) -> Vec<PathBuf> {
    vec![
        unit_path(prefix, RESUME_DROP_IN_DIR),
        PathBuf::from(DRACUT_MODULE_DIR),
    ]
}

pub(crate) fn initramfs_hook_files(generator: InitramfsGenerator) -> Vec<PackagedFile> {
    match generator {
        InitramfsGenerator::Dracut => vec![
            PackagedFile {
                destination: Path::new(DRACUT_MODULE_DIR).join("module-setup.sh"),
                contents: DRACUT_MODULE_SETUP.to_owned(),
                mode: 0o755,
            },
            PackagedFile {
                destination: PathBuf::from(DRACUT_CONF),
                contents: DRACUT_CONF_CONTENTS.to_owned(),
                mode: 0o644,
            },
        ],
        InitramfsGenerator::Mkinitcpio => vec![PackagedFile {
            destination: PathBuf::from(MKINITCPIO_HOOK),
            contents: MKINITCPIO_INSTALL_HOOK.to_owned(),
            mode: 0o644,
        }],
    }
}

pub(crate) fn activate() -> Result<(), SystemdInstallError> {
    systemctl(once("enable").chain(PACKAGED_UNITS.iter().map(|unit| unit.name)))
}

pub(crate) fn deactivate(prefix: &Path) -> Result<(), SystemdInstallError> {
    let installed_units: Vec<&str> = PACKAGED_UNITS
        .iter()
        .map(|unit| unit.name)
        .filter(|unit_name| unit_path(prefix, unit_name).exists())
        .collect();
    if installed_units.is_empty() {
        return Ok(());
    }
    systemctl(once("disable").chain(installed_units))
}

pub(crate) fn reload_units() -> Result<(), SystemdInstallError> {
    systemctl(["daemon-reload"])
}

fn hook_files(generator: InitramfsGenerator) -> HookFiles {
    if initramfs_hook_files(generator)
        .iter()
        .all(|hook_file| hook_file.destination.exists())
    {
        HookFiles::Installed
    } else {
        HookFiles::Missing
    }
}

fn initrd_hook_check(
    generator: InitramfsGenerator,
) -> Result<InitrdHookCheck, SystemdInstallError> {
    match (hook_files(generator), generator) {
        (HookFiles::Missing, _) => Ok(InitrdHookCheck {
            finding: SystemdHealthFinding::InitramfsHook(InitramfsHook::HookFilesMissing(
                generator,
            )),
            initrd_setup: InitrdSetup::Unprepared,
        }),
        (HookFiles::Installed, InitramfsGenerator::Mkinitcpio) => mkinitcpio_hook_check(),
        (HookFiles::Installed, InitramfsGenerator::Dracut) => Ok(InitrdHookCheck {
            finding: SystemdHealthFinding::InitramfsHook(InitramfsHook::DracutModuleInstalled),
            initrd_setup: InitrdSetup::Prepared,
        }),
    }
}

pub(crate) fn health_findings(
    running_version: &'static str,
) -> Result<Vec<SystemdHealthFinding>, SystemdInstallError> {
    let unit_findings = PACKAGED_UNITS
        .iter()
        .map(|unit| {
            Ok([
                installed_unit_finding(unit, running_version)?,
                enabled_unit_finding(unit)?,
            ])
        })
        .collect::<Result<Vec<_>, SystemdInstallError>>()?;
    let hook_checks = InitramfsGenerator::ALL
        .into_iter()
        .filter(|generator| {
            matches!(
                tool_availability(generator.command()),
                ToolAvailability::OnPath
            )
        })
        .map(initrd_hook_check)
        .collect::<Result<Vec<_>, _>>()?;
    let initrd_setup = if hook_checks
        .iter()
        .any(|hook_check| hook_check.initrd_setup == InitrdSetup::Prepared)
    {
        InitrdSetup::Prepared
    } else {
        InitrdSetup::Unprepared
    };
    let initrd_run_finding = initrd_run_finding(initrd_setup, running_version)?;
    let console_findings = match tool_availability(SystemdProgram::Lsinitrd.executable()) {
        ToolAvailability::OnPath => vec![initramfs_console_finding()?],
        ToolAvailability::Missing => Vec::new(),
    };
    Ok(unit_findings
        .into_iter()
        .flatten()
        .chain(hook_checks.into_iter().map(|hook_check| hook_check.finding))
        .chain(once(initrd_run_finding))
        .chain(console_findings)
        .collect())
}
