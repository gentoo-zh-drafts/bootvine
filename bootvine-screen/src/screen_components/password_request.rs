use std::{path::PathBuf, time::Duration};

use crate::screen_components::prompt::Passphrase;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PasswordRequest {
    pub file: PathBuf,
    pub message: String,
    pub socket: PathBuf,
    pub typing_display: TypingDisplay,
    pub not_after: PromptDeadline,
    pub asker: PromptAsker,
    pub hint: RequestHint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswordAnswer {
    pub socket: PathBuf,
    pub passphrase: Passphrase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptDeadline {
    Never,
    At(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptAsker {
    Process(i32),
    Unnamed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypingDisplay {
    Masked,
    Plain,
    Silent,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RequestHint {
    Shown(String),
    Hidden,
}
