use std::{
    env,
    fmt::{self, Display, Formatter},
    io::ErrorKind,
    os::unix::process::CommandExt,
    path::Path,
    process::Command,
};

use bootvine_service_manager::{
    init_system_install::{HealthVerdict, write_health_report},
    install_error::InstallError,
    service_manager::ServiceManager,
};
use rustix::process::geteuid;

use crate::config_reading::{ConfigError, read_config_with_theme};

const CONFIG_PATH: &str = "/etc/bootvine.toml";
const RUNNING_VERSION: &str = env!("CARGO_PKG_VERSION");

pub enum OverallHealth {
    Healthy,
    Unhealthy,
}

enum ConfigFileHealth {
    Valid,
    Missing,
    Invalid { config_error: ConfigError },
}

impl ConfigFileHealth {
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

    fn write_remedy(formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "fix the file; `bootvine defaults` prints every key with its default"
        )
    }
}

impl Display for ConfigFileHealth {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write_health_report(
            formatter,
            self.verdict(),
            |formatter| self.write_statement(formatter),
            Self::write_remedy,
        )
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

fn rerun_as_root() -> InstallError {
    InstallError::SudoSpawn(match env::current_exe() {
        Ok(running_binary) => Command::new("sudo")
            .arg(running_binary)
            .args(env::args_os().skip(1))
            .exec(),
        Err(error) => error,
    })
}

pub fn report_health<Manager: ServiceManager>(
    service_manager: &Manager,
) -> Result<OverallHealth, Manager::InstallError> {
    if !geteuid().is_root() {
        return Err(rerun_as_root().into());
    }
    let manager_findings = service_manager.health_findings(RUNNING_VERSION)?;
    let config_health = config_file_health();
    manager_findings
        .iter()
        .for_each(|finding| println!("{finding}"));
    println!("{config_health}");
    let unhealthy = manager_findings
        .iter()
        .map(Manager::health_verdict)
        .chain([config_health.verdict()])
        .any(|verdict| verdict == HealthVerdict::Unhealthy);
    Ok(if unhealthy {
        OverallHealth::Unhealthy
    } else {
        OverallHealth::Healthy
    })
}
