use std::io;

use bootvine_service_manager::console_session_error::ConsoleSessionError;

#[derive(Debug, thiserror::Error)]
pub enum OpenrcError {
    #[error("watching the OpenRC state directory: {0}")]
    Watch(#[from] io::Error),
    #[error("reading the OpenRC state: {0}")]
    StateDirectory(io::Error),
    #[error(transparent)]
    ConsoleSession(#[from] ConsoleSessionError),
}
