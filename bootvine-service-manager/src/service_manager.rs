use std::{
    error::Error,
    fmt::Display,
    future::Future,
    io,
    path::{Path, PathBuf},
};

use bootvine_screen::{
    boot_model::{
        BootChange, BootProgress, ConsolePrompt, ManagerVocabulary, Phase, RootRequest, RunRequest,
        Scope,
    },
    screen_components::{
        handover::{DisplayManager, ShellStart, StatusRelease},
        password_request::{PasswordAnswer, PasswordRequest, PromptAsker, PromptDeadline},
    },
};
use futures_core::Stream;

use crate::{
    console_session_error::ConsoleSessionError,
    init_system_install::{HealthVerdict, InitramfsGenerator, InitramfsSupport, PackagedFile},
    install_error::InstallError,
};

pub trait ServiceManager: Clone + 'static {
    type ManagerError: Error + From<ConsoleSessionError> + 'static;
    type InstallError: Error + From<InstallError> + 'static;
    type HealthFinding: Display;

    fn packaged_files(&self, prefix: &Path, binary_path: &str) -> Vec<PackagedFile>;

    fn packaged_directories(&self, prefix: &Path) -> Vec<PathBuf>;

    fn initramfs_support(&self) -> InitramfsSupport;

    fn initramfs_hook_files(&self, generator: InitramfsGenerator) -> Vec<PackagedFile>;

    fn activate(&self) -> Result<(), Self::InstallError>;

    fn deactivate(&self, prefix: &Path) -> Result<(), Self::InstallError>;

    fn reload_units(&self) -> Result<(), Self::InstallError>;

    fn health_findings(
        &self,
        running_version: &'static str,
    ) -> Result<Vec<Self::HealthFinding>, Self::InstallError>;

    fn health_verdict(finding: &Self::HealthFinding) -> HealthVerdict;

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
