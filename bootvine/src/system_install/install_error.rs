use std::{
    fmt::{self, Display, Formatter},
    io,
    path::PathBuf,
    process::ExitStatus,
};

#[derive(Clone, Copy, Debug)]
pub enum InstallProgram {
    Systemctl,
    RcUpdate,
    Sudo,
    Lsinitrd,
}

impl InstallProgram {
    pub(super) fn executable(self) -> &'static str {
        match self {
            Self::Systemctl => "systemctl",
            Self::RcUpdate => "rc-update",
            Self::Sudo => "sudo",
            Self::Lsinitrd => "lsinitrd",
        }
    }
}

impl Display for InstallProgram {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.executable())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("{}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    #[error("could not run {program}: {source}")]
    Spawn {
        program: InstallProgram,
        source: io::Error,
    },
    #[error("{program} failed: {status}")]
    Failed {
        program: InstallProgram,
        status: ExitStatus,
    },
    #[error("initramfs hooks exist only for systemd; drop --initrd when installing for OpenRC")]
    InitrdNeedsSystemd,
}
