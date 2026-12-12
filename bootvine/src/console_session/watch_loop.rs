use std::mem;

use bootvine_screen::{
    boot_model::{BootProgress, Phase, RootRequest, RunRequest, Scope},
    boot_view::console_palette::ConsoleLook,
    screen_components::handover::{Handover, StatusRelease, WatchEnding},
    screen_settings::{color_scheme::ColorSettings, config_file::Timing},
};
use bootvine_service_manager::{
    console_session_error::ConsoleSessionError, monotonic_clock::monotonic_now,
    service_manager::ServiceManager,
};
use tracing::{info, warn};

use crate::console_session::{
    live_runtime::{LiveRuntime, LiveSettings, StartedScreen},
    saved_console_state::console_runtime,
    screen_loop::{print_shell_summary, run_screen},
};

pub struct Settings {
    pub scope: Scope,
    pub request: RunRequest,
    pub target: RootRequest,
    pub timing: Timing,
    pub colors: ColorSettings,
    pub hosted_look: ConsoleLook,
}

pub fn run<Manager: ServiceManager>(
    service_manager: Manager,
    settings: &Settings,
) -> Result<(), Manager::ManagerError> {
    console_runtime()?.block_on(watch_with(service_manager, settings))
}

async fn watch_with<Manager: ServiceManager>(
    service_manager: Manager,
    settings: &Settings,
) -> Result<(), Manager::ManagerError> {
    let request = settings.request;
    if settings.scope == Scope::System
        && request == RunRequest::Boot
        && service_manager.boot_progress().await? == BootProgress::Finished
    {
        info!("boot already finished, leaving the console alone");
        return Ok(());
    }
    let phase = service_manager.starting_phase(settings.scope, request);
    watch_live_boot(service_manager, settings, phase).await
}

async fn watch_live_boot<Manager: ServiceManager>(
    service_manager: Manager,
    settings: &Settings,
    phase: Phase,
) -> Result<(), Manager::ManagerError> {
    match settings.scope {
        Scope::System => {
            service_manager
                .clone()
                .quiet_status_output_during(watch_on_console(service_manager, settings, phase))
                .await
        }
        Scope::User => watch_on_console(service_manager, settings, phase)
            .await
            .map(drop),
    }
}

async fn watch_on_console<Manager: ServiceManager>(
    service_manager: Manager,
    settings: &Settings,
    phase: Phase,
) -> Result<StatusRelease, Manager::ManagerError> {
    let abandoning_manager = service_manager.clone();
    let StartedScreen {
        mut runtime,
        mut model,
    } = LiveRuntime::start(
        service_manager,
        LiveSettings {
            scope: settings.scope,
            phase,
            target: settings.target.clone(),
            colors: settings.colors,
            timing: settings.timing,
            hosted_look: settings.hosted_look.clone(),
        },
    )?;
    let mut terminal = ratatui::try_init().map_err(ConsoleSessionError::from)?;
    let inputs = runtime.inputs()?;
    let forget_own_writes = runtime.own_writes_forgetter();
    let outcome = run_screen(
        &mut model,
        inputs,
        |command| runtime.perform(command),
        |deadline, asker| abandoning_manager.password_abandoned(deadline, asker),
        monotonic_now,
        forget_own_writes,
        &mut terminal,
    )
    .await;
    let restored = ratatui::try_restore();
    match outcome {
        Err(cause) => {
            restored
                .inspect_err(|error| {
                    warn!(error = %error, "could not restore the terminal after the watch failed");
                })
                .ok();
            return Err(cause);
        }
        Ok(()) => restored.map_err(ConsoleSessionError::from)?,
    }
    print_shell_summary(&model, monotonic_now()).map_err(ConsoleSessionError::from)?;
    match mem::replace(&mut model.handover_state, Handover::Watching) {
        Handover::Ended(WatchEnding::BootCompleted) => Ok(StatusRelease::AtShutdown),
        Handover::Ended(WatchEnding::ViewerLeft | WatchEnding::ShellTookOver) => {
            Ok(StatusRelease::Immediately)
        }
        Handover::Watching | Handover::HandingOver { .. } | Handover::SettlingForShell { .. } => {
            unreachable!("the screen loop returns only once the watch has ended")
        }
    }
}
