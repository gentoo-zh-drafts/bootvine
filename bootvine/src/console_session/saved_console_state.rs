use std::{
    env::{self, VarError},
    fs::{self, OpenOptions},
    io,
    os::{fd::AsFd, unix::fs::OpenOptionsExt},
};

use bootvine_screen::boot_model::{RootRequest, RunRequest, Scope};
use bootvine_service_manager::{
    console_session_error::ConsoleSessionError, service_manager::ServiceManager,
};
use clap::ValueEnum;
use futures::{StreamExt, TryStreamExt, future::ready, stream::select};
use rustix::{fs::OFlags, io::Errno, stdio::stdin};
use tokio::runtime::{Builder, Runtime};

use crate::console_session::{
    console_takeover::{KERNEL_PRINTK, StdinTerminal, VIRTUAL_TERMINAL_PREFIX, console_level},
    resume_console::{BOOTVINE_TERMINAL_NUMBER, RESUME_CONSOLE_DIRECTORY},
    stream_sources::foreground_terminal_switches,
    virtual_console_ioctls::{activate_virtual_console, active_virtual_console},
};

const SAVED_KERNEL_CONSOLE_LEVEL: &str = "/run/bootvine/kernel-console-level";
const SERVICE_RESULT_VARIABLE: &str = "SERVICE_RESULT";
const CLEAN_SERVICE_RESULT: &str = "success";
const CONDITION_SKIPPED_SERVICE_RESULT: &str = "exec-condition";

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum StatusOutputRestore {
    Always,
    UnlessCleanExit,
}

pub fn save_console_state() -> Result<(), ConsoleSessionError> {
    fs::create_dir_all(RESUME_CONSOLE_DIRECTORY)?;
    fs::write(SAVED_KERNEL_CONSOLE_LEVEL, console_level()?)?;
    Ok(())
}

enum StatusOutputStep {
    Restore,
    Leave,
}

pub fn console_runtime() -> Result<Runtime, ConsoleSessionError> {
    Ok(Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()?)
}

enum ForegroundEvent {
    TerminalActivated(u16),
    JobsChanged,
}

fn console_errno(errno: Errno) -> ConsoleSessionError {
    ConsoleSessionError::from(io::Error::from(errno))
}

pub fn take_shutdown_console<Manager: ServiceManager>(
    service_manager: &Manager,
) -> Result<(), Manager::ManagerError> {
    save_console_state()?;
    console_runtime()?.block_on(async {
        service_manager.silence_status_output().await?;
        let own = match StdinTerminal::try_from(stdin()).map_err(console_errno)? {
            StdinTerminal::VirtualConsole(own) => own,
            StdinTerminal::NotATerminal => BOOTVINE_TERMINAL_NUMBER,
            StdinTerminal::OtherTerminal => return Ok(()),
        };
        let own_terminal = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(OFlags::NOCTTY.bits().cast_signed())
            .open(format!("{VIRTUAL_TERMINAL_PREFIX}{own}"))
            .map_err(ConsoleSessionError::from)?;
        let Some(terminal_switches) =
            foreground_terminal_switches().map_err(ConsoleSessionError::from)?
        else {
            return Ok(());
        };
        let phase = service_manager.starting_phase(Scope::System, RunRequest::Shutdown);
        let job_changes = service_manager
            .boot_changes(phase, Scope::System, RootRequest::ManagerDefault)
            .map(|changed| changed.map(|_| ForegroundEvent::JobsChanged));
        let activations = terminal_switches.map(|switched| {
            switched
                .map(ForegroundEvent::TerminalActivated)
                .map_err(|error| Manager::ManagerError::from(ConsoleSessionError::from(error)))
        });
        if active_virtual_console(own_terminal.as_fd()).map_err(console_errno)? == own {
            return Ok(());
        }
        activate_virtual_console(own_terminal.as_fd(), own).map_err(console_errno)?;
        select(activations, job_changes)
            .try_take_while(|foreground_event| {
                ready(Ok(!matches!(
                    foreground_event,
                    ForegroundEvent::TerminalActivated(active) if *active == own
                )))
            })
            .try_for_each(|_| {
                ready(
                    activate_virtual_console(own_terminal.as_fd(), own)
                        .map_err(|errno| console_errno(errno).into()),
                )
            })
            .await
    })
}

fn restore_kernel_console_level(
    status_output_restore: StatusOutputRestore,
) -> Result<StatusOutputStep, ConsoleSessionError> {
    let service_result = env::var(SERVICE_RESULT_VARIABLE);
    if service_result.as_deref() == Ok(CONDITION_SKIPPED_SERVICE_RESULT) {
        return Ok(StatusOutputStep::Leave);
    }
    fs::write(
        KERNEL_PRINTK,
        fs::read_to_string(SAVED_KERNEL_CONSOLE_LEVEL)?,
    )?;
    Ok(match (status_output_restore, service_result) {
        (StatusOutputRestore::UnlessCleanExit, Ok(service_result))
            if service_result == CLEAN_SERVICE_RESULT =>
        {
            StatusOutputStep::Leave
        }
        (_, Err(unreadable @ VarError::NotUnicode(_))) => return Err(unreadable.into()),
        (StatusOutputRestore::Always, _)
        | (StatusOutputRestore::UnlessCleanExit, Ok(_) | Err(VarError::NotPresent)) => {
            StatusOutputStep::Restore
        }
    })
}

pub fn restore_console_state<Manager: ServiceManager>(
    service_manager: &Manager,
    status_output_restore: StatusOutputRestore,
) -> Result<(), Manager::ManagerError> {
    match restore_kernel_console_level(status_output_restore)? {
        StatusOutputStep::Restore => {
            console_runtime()?.block_on(service_manager.restore_status_output())
        }
        StatusOutputStep::Leave => Ok(()),
    }
}
