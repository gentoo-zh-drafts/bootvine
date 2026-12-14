use std::{
    fmt::{self, Formatter},
    path::PathBuf,
};

pub const INSTALL_GUIDE: &str =
    "https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/install.md";
pub const ISSUE_TRACKER: &str = "https://codeberg.org/wvhulle/bootvine/issues";
pub const REBUILD_INITRAMFS: &str =
    "rebuild the initramfs (dracut --force, mkinitcpio -P, or nixos-rebuild) and reboot";

pub struct PackagedFile {
    pub destination: PathBuf,
    pub contents: String,
    pub mode: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitramfsGenerator {
    Dracut,
    Mkinitcpio,
}

impl InitramfsGenerator {
    pub const ALL: [Self; 2] = [Self::Dracut, Self::Mkinitcpio];

    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::Dracut => "dracut",
            Self::Mkinitcpio => "mkinitcpio",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitramfsSupport {
    Supported,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthVerdict {
    Healthy,
    Advice,
    Unhealthy,
}

pub fn write_health_report<'formatter>(
    formatter: &mut Formatter<'formatter>,
    verdict: HealthVerdict,
    write_statement: impl FnOnce(&mut Formatter<'formatter>) -> fmt::Result,
    write_remedy: impl FnOnce(&mut Formatter<'formatter>) -> fmt::Result,
) -> fmt::Result {
    let mark = match verdict {
        HealthVerdict::Healthy => "✓",
        HealthVerdict::Advice => "•",
        HealthVerdict::Unhealthy => "✗",
    };
    write!(formatter, "{mark} ")?;
    write_statement(formatter)?;
    match verdict {
        HealthVerdict::Healthy => Ok(()),
        HealthVerdict::Advice | HealthVerdict::Unhealthy => {
            writeln!(formatter)?;
            write!(formatter, "    → ")?;
            write_remedy(formatter)
        }
    }
}
