use std::{
    future::{Future, pending, ready},
    io,
    pin::pin,
};

use bootvine_screen::{
    boot_model::{BootProgress, Scope},
    screen_components::handover::StatusRelease,
};
use futures::{
    StreamExt,
    future::{Either, select},
};
use tokio::signal::unix::{Signal as OsSignal, SignalKind, signal};
use tracing::{error, warn};

use crate::{
    link_error::{LinkError, LinkFailure},
    systemd_bus::{BusConnection, Signal, StatusOutput},
};

async fn boot_finish_or_lost_connection() -> Result<(), LinkFailure> {
    let mut connection = BusConnection::open(Scope::System).await?;
    connection.subscribe().await?;
    if connection.boot_progress().await? == BootProgress::InProgress {
        connection
            .into_signals()
            .any(|signal| ready(matches!(signal, Signal::BootFinished)))
            .await;
    }
    Ok(())
}

async fn termination_request(listener: io::Result<OsSignal>) {
    match listener {
        Ok(mut listener) => {
            listener.recv().await;
        }
        Err(error) => {
            warn!(error = %error, "could not listen for SIGTERM, waiting for the boot only");
            pending::<()>().await;
        }
    }
}

async fn termination_or_boot_finish(terminated: impl Future<Output = ()>) {
    if let Either::Right((Err(error), _)) =
        select(pin!(terminated), pin!(boot_finish_or_lost_connection())).await
    {
        warn!(error = %error, "could not follow the boot to its end");
    }
}

pub(crate) async fn restore_status_after_watch<Failure: From<LinkError>>(
    watch: impl Future<Output = Result<StatusRelease, Failure>>,
) -> Result<(), Failure> {
    let terminated = termination_request(signal(SignalKind::terminate()));
    match watch.await {
        Ok(StatusRelease::Immediately) => {
            change_status_output(StatusOutput::Configured)
                .await
                .map_err(LinkError::from)?;
        }
        Ok(StatusRelease::AtShutdown) => termination_or_boot_finish(terminated).await,
        Err(watch_error) => {
            termination_or_boot_finish(terminated).await;
            if let Err(error) = change_status_output(StatusOutput::Configured).await {
                error!(error = %error, "could not restore the status output of systemd");
            }
            return Err(watch_error);
        }
    }
    Ok(())
}

pub(crate) async fn change_status_output(output: StatusOutput) -> Result<(), LinkFailure> {
    BusConnection::open(Scope::System)
        .await?
        .change_status_output(output)
        .await
}
