use std::{error::Error, future::Future, io};

use futures_core::Stream;

use crate::{
    boot_model::{
        BootChange, BootProgress, ConsolePrompt, ManagerVocabulary, Phase, RootRequest, RunRequest,
        Scope,
    },
    screen_components::{
        handover::{DisplayManager, ShellStart, StatusRelease},
        password_request::{PasswordAnswer, PasswordRequest, PromptAsker, PromptDeadline},
    },
};

pub trait ServiceManager: Clone + 'static {
    type ManagerError: Error + 'static;

    fn vocabulary(&self) -> ManagerVocabulary;

    fn starting_phase(&self, scope: Scope, request: RunRequest) -> Phase;

    fn boot_progress(&self) -> impl Future<Output = Result<BootProgress, Self::ManagerError>>;

    fn boot_changes(
        &self,
        phase: Phase,
        scope: Scope,
        root: RootRequest,
    ) -> impl Stream<Item = Result<Vec<BootChange>, Self::ManagerError>> + use<Self>;

    fn password_requests(
        &self,
    ) -> impl Stream<Item = Result<Vec<PasswordRequest>, Self::ManagerError>> + use<Self>;

    fn password_abandoned(
        &self,
        deadline: PromptDeadline,
        asker: PromptAsker,
    ) -> impl Future<Output = Result<(), Self::ManagerError>> + use<Self>;

    fn console_prompt(&self) -> Result<ConsolePrompt, Self::ManagerError>;

    fn console_prompts(
        &self,
    ) -> impl Stream<Item = Result<ConsolePrompt, Self::ManagerError>> + use<Self>;

    fn answer_password(&self, answer: PasswordAnswer) -> impl Future<Output = io::Result<()>>;

    fn shell_start(&self) -> impl Future<Output = Result<ShellStart, Self::ManagerError>>;

    fn display_manager(&self) -> impl Future<Output = Result<DisplayManager, Self::ManagerError>>;

    fn restore_status_output(&self) -> impl Future<Output = Result<(), Self::ManagerError>>;

    fn silence_status_output(&self) -> impl Future<Output = Result<(), Self::ManagerError>>;

    fn quiet_status_output_during<Outer: From<Self::ManagerError>>(
        &self,
        watch: impl Future<Output = Result<StatusRelease, Outer>>,
    ) -> impl Future<Output = Result<(), Outer>>;
}
