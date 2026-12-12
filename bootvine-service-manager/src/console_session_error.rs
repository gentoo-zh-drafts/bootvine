use std::{env::VarError, io};

#[derive(Debug, thiserror::Error)]
pub enum ConsoleSessionError {
    #[error("console: {0}")]
    Console(#[from] io::Error),
    #[error("reading SERVICE_RESULT: {0}")]
    ServiceResult(#[from] VarError),
}
