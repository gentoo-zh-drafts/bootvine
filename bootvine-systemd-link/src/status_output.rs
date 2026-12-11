use std::{
    future::{Future, pending, ready},
    io,
    pin::pin,
};

use bootvine_screen::{
    boot_model::{BootProgress, Scope},
    screen_components::handover::StatusRelease,
};
use futures::{FutureExt, TryStreamExt, future::select};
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
            .into_signal_batches()
            .try_any(|signals| {
                ready(
                    signals
                        .iter()
                        .any(|signal| matches!(signal, Signal::BootFinished)),
                )
            })
            .await?;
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

enum StatusWatchEnding {
    Terminated,
    BootFollowed(Result<(), LinkFailure>),
}

async fn termination_or_boot_finish(terminated: impl Future<Output = ()>) {
    let (ending, _) = select(
        pin!(terminated.map(|()| StatusWatchEnding::Terminated)),
        pin!(boot_finish_or_lost_connection().map(StatusWatchEnding::BootFollowed)),
    )
    .await
    .factor_first();
    match ending {
        StatusWatchEnding::BootFollowed(Err(error)) => {
            warn!(error = %error, "could not follow the boot to its end");
        }
        StatusWatchEnding::Terminated | StatusWatchEnding::BootFollowed(Ok(())) => {}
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
