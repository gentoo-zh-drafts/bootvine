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

pub trait HealthAssessment {
    fn verdict(&self) -> HealthVerdict;
    fn write_statement(&self, formatter: &mut Formatter<'_>) -> fmt::Result;
    fn write_remedy(&self, formatter: &mut Formatter<'_>) -> fmt::Result;

    fn write_report(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let verdict = self.verdict();
        let mark = match verdict {
            HealthVerdict::Healthy => "✓",
            HealthVerdict::Advice => "•",
            HealthVerdict::Unhealthy => "✗",
        };
        write!(formatter, "{mark} ")?;
        self.write_statement(formatter)?;
        match verdict {
            HealthVerdict::Healthy => Ok(()),
            HealthVerdict::Advice | HealthVerdict::Unhealthy => {
                write!(formatter, "\n    → ")?;
                self.write_remedy(formatter)
            }
        }
    }
}
