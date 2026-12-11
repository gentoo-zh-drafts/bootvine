use std::{env::VarError, io};

#[cfg(feature = "openrc")]
use bootvine_openrc_link::OpenrcError;
#[cfg(feature = "systemd")]
use bootvine_systemd_link::LinkError;

#[cfg(feature = "fontconfig")]
use crate::console_session::terminal_font_coverage::GlyphProbeError;

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[cfg(feature = "systemd")]
    #[error(transparent)]
    Systemd(#[from] LinkError),
    #[cfg(feature = "openrc")]
    #[error(transparent)]
    Openrc(#[from] OpenrcError),
    #[error("console: {0}")]
    Console(#[from] io::Error),
    #[error("reading SERVICE_RESULT: {0}")]
    ServiceResult(#[from] VarError),
    #[error("no supported service manager is running")]
    NoServiceManager,
    #[cfg(feature = "fontconfig")]
    #[error("terminal font: {0}")]
    TerminalFont(#[from] GlyphProbeError),
}
