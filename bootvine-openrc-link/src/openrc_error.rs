use std::io;

#[derive(Debug, thiserror::Error)]
pub enum OpenrcError {
    #[error("watching the OpenRC state directory: {0}")]
    Watch(#[from] io::Error),
    #[error("reading the OpenRC state: {0}")]
    StateDirectory(io::Error),
}
