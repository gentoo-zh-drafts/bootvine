use std::{
    future::{Future, pending, ready},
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
use bootvine_service_manager::{
    init_system_install::{HealthVerdict, InitramfsGenerator, InitramfsSupport, PackagedFile},
    service_manager::ServiceManager,
};
use futures::{Stream, StreamExt, TryStreamExt, stream};

use crate::{
    boot_feed::boot_change_stream,
    openrc_error::OpenrcError,
    openrc_install::{self, OpenrcHealthFinding, OpenrcInstallError},
    openrc_vocabulary::{BOOT_RUNLEVELS, HANDOFF_SERVICE, PROMPTING_SERVICES, openrc_vocabulary},
    state_directory::{
        OpenrcPaths, Runlevel, RunlevelChange, ServiceState, StateSnapshot, read_snapshot,
        state_changes,
    },
};

#[derive(Clone, Debug, Default)]
pub struct OpenrcLink {
    paths: OpenrcPaths,
}

impl From<&StateSnapshot> for ConsolePrompt {
    fn from(snapshot: &StateSnapshot) -> Self {
        if PROMPTING_SERVICES
            .iter()
            .any(|service| snapshot.service_state(service) == ServiceState::Starting)
        {
            Self::Showing
        } else {
            Self::Absent
        }
    }
}

impl From<&StateSnapshot> for BootProgress {
    fn from(snapshot: &StateSnapshot) -> Self {
        let last_runlevel = BOOT_RUNLEVELS[BOOT_RUNLEVELS.len() - 1];
        match (&snapshot.runlevel, snapshot.change) {
            (Runlevel::Named(runlevel), RunlevelChange::Settled) if runlevel == last_runlevel => {
                Self::Finished
            }
            _ => Self::InProgress,
        }
    }
}

impl ServiceManager for OpenrcLink {
    type ManagerError = OpenrcError;
    type InstallError = OpenrcInstallError;
    type HealthFinding = OpenrcHealthFinding;

    fn packaged_files(&self, _prefix: &Path, binary_path: &str) -> Vec<PackagedFile> {
        openrc_install::packaged_files(binary_path)
    }

    fn packaged_directories(&self, _prefix: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    fn initramfs_support(&self) -> InitramfsSupport {
        InitramfsSupport::Unsupported
    }

    fn initramfs_hook_files(&self, _generator: InitramfsGenerator) -> Vec<PackagedFile> {
        Vec::new()
    }

    fn activate(&self) -> Result<(), OpenrcInstallError> {
        openrc_install::activate()
    }

    fn deactivate(&self, _prefix: &Path) -> Result<(), OpenrcInstallError> {
        openrc_install::deactivate()
    }

    fn reload_units(&self) -> Result<(), OpenrcInstallError> {
        Ok(())
    }

    fn health_findings(
        &self,
        _running_version: &'static str,
    ) -> Result<Vec<OpenrcHealthFinding>, OpenrcInstallError> {
        Ok(openrc_install::health_findings())
    }

    fn health_verdict(finding: &OpenrcHealthFinding) -> HealthVerdict {
        finding.verdict()
    }

    fn vocabulary(&self) -> ManagerVocabulary {
        openrc_vocabulary()
    }

    fn starting_phase(&self, scope: Scope, request: RunRequest) -> Phase {
        match (request, scope) {
            (RunRequest::Shutdown, _) => Phase::Shutdown,
            (RunRequest::Boot, Scope::User) => Phase::User,
            (RunRequest::Boot, Scope::System) => Phase::Host,
        }
    }

    fn boot_progress(&self) -> impl Future<Output = Result<BootProgress, OpenrcError>> {
        ready(
            read_snapshot(&self.paths)
                .map(|snapshot| BootProgress::from(&snapshot))
                .map_err(OpenrcError::StateDirectory),
        )
    }

    fn boot_changes(
        &self,
        phase: Phase,
        _scope: Scope,
        _root: RootRequest,
    ) -> impl Stream<Item = Result<Vec<BootChange>, OpenrcError>> + use<> {
        boot_change_stream(self.paths.clone(), phase)
    }

    fn password_requests(
        &self,
    ) -> impl Stream<Item = Result<Vec<PasswordRequest>, OpenrcError>> + use<> {
        stream::pending()
    }

    fn password_abandoned(
        &self,
        _deadline: PromptDeadline,
        _asker: PromptAsker,
    ) -> impl Future<Output = Result<(), OpenrcError>> + use<> {
        pending()
    }

    fn console_prompt(&self) -> Result<ConsolePrompt, OpenrcError> {
        let snapshot = read_snapshot(&self.paths).map_err(OpenrcError::StateDirectory)?;
        Ok(ConsolePrompt::from(&snapshot))
    }

    fn console_prompts(&self) -> impl Stream<Item = Result<ConsolePrompt, OpenrcError>> + use<> {
        let paths = self.paths.clone();
        let followed_prompts = state_changes(&paths).map(|state_change_events| {
            state_change_events.map(move |state_change| {
                state_change?;
                let snapshot = read_snapshot(&paths).map_err(OpenrcError::StateDirectory)?;
                Ok(ConsolePrompt::from(&snapshot))
            })
        });
        stream::once(ready(followed_prompts.map_err(OpenrcError::Watch))).try_flatten()
    }

    fn answer_password(&self, _answer: PasswordAnswer) -> impl Future<Output = io::Result<()>> {
        ready(Err(io::ErrorKind::Unsupported.into()))
    }

    fn shell_start(&self) -> impl Future<Output = Result<ShellStart, OpenrcError>> {
        ready(Ok(ShellStart::NotStarting))
    }

    fn display_manager(&self) -> impl Future<Output = Result<DisplayManager, OpenrcError>> {
        ready(
            read_snapshot(&self.paths)
                .map(|snapshot| match snapshot.service_state(HANDOFF_SERVICE) {
                    ServiceState::Starting | ServiceState::Started => DisplayManager::Running,
                    ServiceState::Stopped
                    | ServiceState::Inactive
                    | ServiceState::Stopping
                    | ServiceState::Failed => DisplayManager::NotRunning,
                })
                .map_err(OpenrcError::StateDirectory),
        )
    }

    fn restore_status_output(&self) -> impl Future<Output = Result<(), OpenrcError>> {
        ready(Ok(()))
    }

    fn silence_status_output(&self) -> impl Future<Output = Result<(), OpenrcError>> {
        ready(Ok(()))
    }

    async fn quiet_status_output_during<Outer: From<OpenrcError>>(
        &self,
        watch: impl Future<Output = Result<StatusRelease, Outer>>,
    ) -> Result<(), Outer> {
        watch.await.map(drop)
    }
}
