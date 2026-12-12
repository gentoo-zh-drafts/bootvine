use std::{
    env::{self, VarError},
    fs, io,
};

use bootvine_service_manager::{
    console_session_error::ConsoleSessionError, service_manager::ServiceManager,
};
use clap::ValueEnum;
use tokio::runtime::{Builder, Runtime};

use crate::console_session::{
    console_takeover::{KERNEL_PRINTK, bring_own_terminal_forward, console_level},
    resume_console::RESUME_CONSOLE_DIRECTORY,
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

pub fn take_shutdown_console<Manager: ServiceManager>(
    service_manager: &Manager,
) -> Result<(), Manager::ManagerError> {
    save_console_state()?;
    bring_own_terminal_forward()
        .map_err(|errno| ConsoleSessionError::from(io::Error::from(errno)))?;
    console_runtime()?.block_on(service_manager.silence_status_output())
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
