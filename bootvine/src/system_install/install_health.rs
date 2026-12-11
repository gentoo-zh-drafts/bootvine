use std::{
    env,
    fmt::{self, Display, Formatter},
    io::{self, ErrorKind},
    os::unix::process::CommandExt,
    path::Path,
    process::Command,
};

use bootvine_screen::{
    init_system_install::{HealthAssessment, HealthVerdict},
    service_manager::ServiceManager,
};
use rustix::process::geteuid;

use crate::{
    config_reading::{ConfigError, read_config_with_theme},
    system_install::{
        install_error::InstallError,
        install_files::{InstalledManager, running_manager},
    },
};

const CONFIG_PATH: &str = "/etc/bootvine.toml";
const RUNNING_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, thiserror::Error)]
pub enum HealthError {
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("cannot rerun as root with sudo: {0}")]
    Elevation(io::Error),
}

pub enum OverallHealth {
    Healthy,
    Unhealthy,
}

enum ConfigFileHealth {
    Valid,
    Missing,
    Invalid { config_error: ConfigError },
}

impl HealthAssessment for ConfigFileHealth {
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

impl Display for ConfigFileHealth {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.write_report(formatter)
    }
}

fn config_file_health() -> ConfigFileHealth {
    match read_config_with_theme(Path::new(CONFIG_PATH)) {
        Ok(_) => ConfigFileHealth::Valid,
        Err(ConfigError::Unreadable(error)) if error.kind() == ErrorKind::NotFound => {
            ConfigFileHealth::Missing
        }
        Err(config_error) => ConfigFileHealth::Invalid { config_error },
    }
}

fn rerun_as_root() -> HealthError {
    HealthError::Elevation(match env::current_exe() {
        Ok(running_binary) => Command::new("sudo")
            .arg(running_binary)
            .args(env::args_os().skip(1))
            .exec(),
        Err(error) => error,
    })
}

fn health_with<Manager: ServiceManager>(
    service_manager: &Manager,
) -> Result<OverallHealth, HealthError>
where
    InstallError: From<Manager::InstallError>,
{
    let manager_findings = service_manager
        .health_findings(RUNNING_VERSION)
        .map_err(InstallError::from)?;
    let config_health = config_file_health();
    manager_findings
        .iter()
        .for_each(|finding| println!("{finding}"));
    println!("{config_health}");
    let unhealthy = manager_findings
        .iter()
        .map(HealthAssessment::verdict)
        .chain([config_health.verdict()])
        .any(|verdict| verdict == HealthVerdict::Unhealthy);
    Ok(if unhealthy {
        OverallHealth::Unhealthy
    } else {
        OverallHealth::Healthy
    })
}

pub fn report_health() -> Result<OverallHealth, HealthError> {
    if !geteuid().is_root() {
        return Err(rerun_as_root());
    }
    match running_manager() {
        #[cfg(feature = "systemd")]
        InstalledManager::Systemd(service_manager) => health_with(&service_manager),
        #[cfg(feature = "openrc")]
        InstalledManager::Openrc(service_manager) => health_with(&service_manager),
    }
}
