use std::{
    fmt::{self, Formatter},
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

use bootvine_service_manager::{
    init_system_install::{HealthVerdict, INSTALL_GUIDE, PackagedFile, write_health_report},
    install_error::InstallError,
};

pub(crate) const PACKAGED_BINARY_PATH: &str = "/usr/bin/bootvine";
const SERVICE_SCRIPT_PATH: &str = "/etc/init.d/bootvine";
const SERVICE_SCRIPT: &str = include_str!("../system-files/openrc/bootvine");
const SERVICE_NAME: &str = "bootvine";
const SERVICE_RUNLEVEL: &str = "sysinit";
const RUNLEVELS_DIRECTORY: &str = "/etc/runlevels";

#[derive(Debug, thiserror::Error)]
pub enum OpenrcInstallError {
    #[error("could not run rc-update: {0}")]
    Spawn(io::Error),
    #[error("rc-update failed: {0}")]
    Failed(ExitStatus),
    #[error(transparent)]
    InstallStep(#[from] InstallError),
}

pub enum FilePresence {
    Present,
    Absent,
}

pub enum OpenrcHealthFinding {
    Script(FilePresence),
    Runlevel(FilePresence),
}

fn rc_update(action: &str) -> Result<(), OpenrcInstallError> {
    let status = Command::new("rc-update")
        .args([action, SERVICE_NAME, SERVICE_RUNLEVEL])
        .status()
        .map_err(OpenrcInstallError::Spawn)?;
    if status.success() {
        Ok(())
    } else {
        Err(OpenrcInstallError::Failed(status))
    }
}

fn runlevel_link() -> PathBuf {
    Path::new(RUNLEVELS_DIRECTORY)
        .join(SERVICE_RUNLEVEL)
        .join(SERVICE_NAME)
}

fn file_presence(path: &Path) -> FilePresence {
    if path.exists() {
        FilePresence::Present
    } else {
        FilePresence::Absent
    }
}

pub(crate) fn packaged_files(binary_path: &str) -> Vec<PackagedFile> {
    vec![PackagedFile {
        destination: PathBuf::from(SERVICE_SCRIPT_PATH),
        contents: SERVICE_SCRIPT.replace(PACKAGED_BINARY_PATH, binary_path),
        mode: 0o755,
    }]
}

pub(crate) fn activate() -> Result<(), OpenrcInstallError> {
    rc_update("add")
}

pub(crate) fn deactivate() -> Result<(), OpenrcInstallError> {
    match file_presence(&runlevel_link()) {
        FilePresence::Present => rc_update("del"),
        FilePresence::Absent => Ok(()),
    }
}

pub(crate) fn health_findings() -> Vec<OpenrcHealthFinding> {
    vec![
        OpenrcHealthFinding::Script(file_presence(Path::new(SERVICE_SCRIPT_PATH))),
        OpenrcHealthFinding::Runlevel(file_presence(&runlevel_link())),
    ]
}

impl OpenrcHealthFinding {
    pub(crate) fn verdict(&self) -> HealthVerdict {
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
                write!(formatter, "{SERVICE_SCRIPT_PATH} is installed")
            }
            Self::Script(FilePresence::Absent) => {
                write!(formatter, "{SERVICE_SCRIPT_PATH} is not installed")
            }
            Self::Runlevel(FilePresence::Present) => write!(
                formatter,
                "{SERVICE_NAME} is in the {SERVICE_RUNLEVEL} runlevel"
            ),
            Self::Runlevel(FilePresence::Absent) => write!(
                formatter,
                "{SERVICE_NAME} is not in the {SERVICE_RUNLEVEL} runlevel"
            ),
        }
    }

    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Script(_) => write!(
                formatter,
                "install bootvine as described in {INSTALL_GUIDE}"
            ),
            Self::Runlevel(_) => {
                write!(formatter, "rc-update add {SERVICE_NAME} {SERVICE_RUNLEVEL}")
            }
        }
    }
}

impl fmt::Display for OpenrcHealthFinding {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_health_report(
            formatter,
            self.verdict(),
            |formatter| self.write_statement(formatter),
            |formatter| self.write_remedy(formatter),
        )
    }
}
