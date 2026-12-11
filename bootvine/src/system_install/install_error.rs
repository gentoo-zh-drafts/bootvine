use std::{io, path::PathBuf, process::ExitStatus};

#[cfg(feature = "openrc")]
use bootvine_openrc_link::OpenrcInstallError;
#[cfg(feature = "systemd")]
use bootvine_systemd_link::SystemdInstallError;

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("{}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    #[error("could not rerun with sudo: {0}")]
    SudoSpawn(io::Error),
    #[error("sudo failed: {0}")]
    SudoFailed(ExitStatus),
    #[error("this service manager has no initramfs hooks; drop --initrd")]
    InitramfsUnsupported,
    #[cfg(feature = "systemd")]
    #[error(transparent)]
    Systemd(#[from] SystemdInstallError),
    #[cfg(feature = "openrc")]
    #[error(transparent)]
    Openrc(#[from] OpenrcInstallError),
}
