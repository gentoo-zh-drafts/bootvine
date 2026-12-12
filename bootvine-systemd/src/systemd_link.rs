use std::{
    future::{Future, ready},
    io,
    path::{Path, PathBuf},
};

use bootvine_screen::{
    boot_model::{
        ActiveState, BootChange, BootProgress, ConsolePrompt, JobKind, ManagerVocabulary, Phase,
        RootRequest, RunRequest, Scope,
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
use futures::{FutureExt, Stream, StreamExt, stream};

use crate::{
    boot_feed::boot_change_stream,
    link_error::{LinkError, LinkFailure},
    password_agent::{console_prompt, password_request_stream, send_answer, until_abandoned},
    status_output::{change_status_output, restore_status_after_watch},
    switch_root::INITRD_RELEASE,
    systemd_bus::{BusConnection, StatusOutput, UnitLookup},
    systemd_install::{self, SystemdHealthFinding, SystemdInstallError},
    systemd_vocabulary::{HANDOFF_UNIT, SHELL_UNITS, systemd_vocabulary},
};

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemdLink;

async fn queried_boot_progress() -> Result<BootProgress, LinkFailure> {
    BusConnection::open(Scope::System)
        .await?
        .boot_progress()
        .await
}

async fn queried_shell_start() -> Result<ShellStart, LinkFailure> {
    let jobs = BusConnection::open(Scope::System)
        .await?
        .list_jobs()
        .await?;
    let starting = jobs
        .iter()
        .any(|job| job.kind == JobKind::BringsUp && SHELL_UNITS.contains(&job.unit.as_str()));
    Ok(if starting {
        ShellStart::Starting
    } else {
        ShellStart::NotStarting
    })
}

async fn queried_display_manager() -> Result<DisplayManager, LinkFailure> {
    let UnitLookup::Loaded(fetched) = BusConnection::open(Scope::System)
        .await?
        .fetch_unit(HANDOFF_UNIT)
        .await?
    else {
        return Ok(DisplayManager::NotRunning);
    };
    Ok(match fetched.activity.state {
        ActiveState::Active | ActiveState::Activating | ActiveState::Reloading => {
            DisplayManager::Running
        }
        ActiveState::Unknown
        | ActiveState::Deactivating
        | ActiveState::Failed
        | ActiveState::Inactive => DisplayManager::NotRunning,
    })
}

impl ServiceManager for SystemdLink {
    type ManagerError = LinkError;
    type InstallError = SystemdInstallError;
    type HealthFinding = SystemdHealthFinding;

    fn packaged_files(&self, prefix: &Path, binary_path: &str) -> Vec<PackagedFile> {
        systemd_install::packaged_files(prefix, binary_path)
    }

    fn packaged_directories(&self, prefix: &Path) -> Vec<PathBuf> {
        systemd_install::packaged_directories(prefix)
    }

    fn initramfs_support(&self) -> InitramfsSupport {
        InitramfsSupport::Supported
    }

    fn initramfs_hook_files(&self, generator: InitramfsGenerator) -> Vec<PackagedFile> {
        systemd_install::initramfs_hook_files(generator)
    }

    fn activate(&self) -> Result<(), SystemdInstallError> {
        systemd_install::activate()
    }

    fn deactivate(&self, prefix: &Path) -> Result<(), SystemdInstallError> {
        systemd_install::deactivate(prefix)
    }

    fn reload_units(&self) -> Result<(), SystemdInstallError> {
        systemd_install::reload_units()
    }

    fn health_findings(
        &self,
        running_version: &'static str,
    ) -> Result<Vec<SystemdHealthFinding>, SystemdInstallError> {
        systemd_install::health_findings(running_version)
    }

    fn health_verdict(finding: &SystemdHealthFinding) -> HealthVerdict {
        finding.verdict()
    }

    fn vocabulary(&self) -> ManagerVocabulary {
        systemd_vocabulary()
    }

    fn starting_phase(&self, scope: Scope, request: RunRequest) -> Phase {
        match (request, scope) {
            (RunRequest::Shutdown, _) => Phase::Shutdown,
            (RunRequest::Boot, Scope::User) => Phase::User,
            (RunRequest::Boot, Scope::System) if Path::new(INITRD_RELEASE).exists() => {
                Phase::Initrd
            }
            (RunRequest::Boot, Scope::System) => Phase::Host,
        }
    }

    async fn boot_progress(&self) -> Result<BootProgress, LinkError> {
        Ok(queried_boot_progress().await?)
    }

    fn boot_changes(
        &self,
        phase: Phase,
        scope: Scope,
        root: RootRequest,
    ) -> impl Stream<Item = Result<Vec<BootChange>, LinkError>> + use<> {
        boot_change_stream(phase, scope, root)
    }

    fn password_requests(
        &self,
    ) -> impl Stream<Item = Result<Vec<PasswordRequest>, LinkError>> + use<> {
        password_request_stream().map(|listed| Ok(listed.map_err(LinkFailure::from)?))
    }

    fn password_abandoned(
        &self,
        deadline: PromptDeadline,
        asker: PromptAsker,
    ) -> impl Future<Output = Result<(), LinkError>> + use<> {
        until_abandoned(deadline, asker).map(|abandoned| Ok(abandoned.map_err(LinkFailure::from)?))
    }

    fn console_prompt(&self) -> Result<ConsolePrompt, LinkError> {
        Ok(console_prompt().map_err(LinkFailure::from)?)
    }

    fn console_prompts(&self) -> impl Stream<Item = Result<ConsolePrompt, LinkError>> + use<> {
        stream::pending()
    }

    fn answer_password(&self, answer: PasswordAnswer) -> impl Future<Output = io::Result<()>> {
        ready(send_answer(&answer))
    }

    async fn shell_start(&self) -> Result<ShellStart, LinkError> {
        Ok(queried_shell_start().await?)
    }

    async fn display_manager(&self) -> Result<DisplayManager, LinkError> {
        Ok(queried_display_manager().await?)
    }

    async fn restore_status_output(&self) -> Result<(), LinkError> {
        Ok(change_status_output(StatusOutput::Configured).await?)
    }

    async fn silence_status_output(&self) -> Result<(), LinkError> {
        Ok(change_status_output(StatusOutput::Silent).await?)
    }

    async fn quiet_status_output_during<Outer: From<LinkError>>(
        &self,
        watch: impl Future<Output = Result<StatusRelease, Outer>>,
    ) -> Result<(), Outer> {
        restore_status_after_watch(watch).await
    }
}
