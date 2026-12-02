use std::{
    future::{Future, pending, poll_fn},
    io::{self, Write},
    iter,
    ops::ControlFlow,
    path::PathBuf,
    pin::pin,
    task::{Context, Poll},
    time::Duration,
};

use bootvine_screen::{
    boot_view::{BootProjection, project_boot},
    screen_components::{
        console_claim::Refresh,
        handover::Handover,
        password_request::{PromptAsker, PromptDeadline},
        screen_application::{
            Command, Message, Model, ScreenView, Subscription, subscriptions, update, view,
        },
    },
};
use crossterm::{
    cursor::{MoveTo, Show},
    execute,
    style::ResetColor,
    terminal::{Clear, ClearType, size},
};
use futures::{FutureExt, Stream, StreamExt, stream::FuturesUnordered};
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
    buffer::{Buffer, CellDiffOption},
    layout::Rect,
    widgets::Widget,
};
use tokio::time::sleep;

use crate::console_session::{run_error::RunError, stream_sources::FRAME_INTERVAL};

const INPUT_BATCH: usize = 64;
const PROJECTION_REFRESH: Duration = Duration::from_millis(100);
const ROWS_LEFT_FOR_SHELL: u16 = 8;

pub enum Performed<Finishing> {
    Now(Vec<Message>),
    Later(Finishing),
}

pub struct ScreenInputs<Batches, Messages> {
    pub batches: Batches,
    pub messages: Messages,
}

pub trait ScreenRuntime {
    fn perform(
        &mut self,
        command: Command,
    ) -> Performed<impl Future<Output = Vec<Message>> + use<Self>>;
    fn inputs(
        &self,
    ) -> Result<
        ScreenInputs<
            impl Stream<Item = Result<Vec<Message>, RunError>> + use<Self>,
            impl Stream<Item = Message> + use<Self>,
        >,
        RunError,
    >;
    fn abandonment(
        &self,
        deadline: PromptDeadline,
        asker: PromptAsker,
    ) -> impl Future<Output = ()> + use<Self>;
    fn now(&self) -> Duration;
    fn drawn(&mut self) {}
}

#[derive(PartialEq, Eq)]
enum WatchedRequest {
    Asked {
        file: PathBuf,
        deadline: PromptDeadline,
        asker: PromptAsker,
    },
    Nothing,
}

impl From<&[Subscription]> for WatchedRequest {
    fn from(subscriptions: &[Subscription]) -> Self {
        subscriptions
            .iter()
            .find_map(|subscription| match subscription {
                Subscription::AbandonmentOf {
                    file,
                    deadline,
                    asker,
                } => Some(Self::Asked {
                    file: file.clone(),
                    deadline: *deadline,
                    asker: *asker,
                }),
                Subscription::FrameTicks | Subscription::DeadlineAt(_) => None,
            })
            .unwrap_or(Self::Nothing)
    }
}

struct Wakeup {
    after: Duration,
    message: Message,
}

#[expect(
    clippy::disallowed_methods,
    reason = "a deadline already behind the clock passes at once"
)]
fn scheduled_wakeup(subscription: &Subscription, now: Duration) -> Option<Wakeup> {
    match subscription {
        Subscription::FrameTicks => Some(Wakeup {
            after: FRAME_INTERVAL,
            message: Message::Tick,
        }),
        Subscription::DeadlineAt(deadline) => Some(Wakeup {
            after: deadline.saturating_sub(now),
            message: Message::DeadlinePassed,
        }),
        Subscription::AbandonmentOf { .. } => None,
    }
}

async fn next_wakeup(subscriptions: &[Subscription], now: Duration) -> Message {
    let earliest = subscriptions
        .iter()
        .filter_map(|subscription| scheduled_wakeup(subscription, now))
        .min_by_key(|wakeup| wakeup.after);
    match earliest {
        Some(wakeup) => {
            sleep(wakeup.after).await;
            wakeup.message
        }
        None => pending().await,
    }
}

fn ready_items<Source: Stream + Unpin>(
    source: &mut Source,
    context: &mut Context<'_>,
) -> impl Iterator<Item = Source::Item> {
    iter::from_fn(move || match source.poll_next_unpin(context) {
        Poll::Ready(arrived) => arrived,
        Poll::Pending => None,
    })
}

enum ProjectionCache {
    Built {
        projection: BootProjection,
        built_at: Duration,
    },
    Stale,
}

impl ProjectionCache {
    #[expect(
        clippy::disallowed_methods,
        reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                  arrive out of order; treating such a projection as fresh keeps the screen up"
    )]
    fn current(&mut self, model: &Model, now: Duration) -> &BootProjection {
        if let Self::Built { built_at, .. } = self
            && now.saturating_sub(*built_at) >= PROJECTION_REFRESH
        {
            *self = Self::Stale;
        }
        if let Self::Stale = self {
            *self = Self::Built {
                projection: project_boot(&model.boot, &model.timing, now),
                built_at: now,
            };
        }
        match self {
            Self::Built { projection, .. } => projection,
            Self::Stale => unreachable!("a stale projection was rebuilt just above"),
        }
    }
}

enum WatchContinuation {
    Continues,
    Ended,
}

fn deliver_messages<Runtime: ScreenRuntime, Finishing>(
    model: &mut Model,
    runtime: &mut Runtime,
    perform: &impl Fn(&mut Runtime, Command) -> Performed<Finishing>,
    pending_commands: &FuturesUnordered<Finishing>,
    messages: Vec<Message>,
) -> WatchContinuation {
    if messages.is_empty() {
        return WatchContinuation::Continues;
    }
    let followed_up = messages
        .into_iter()
        .try_fold(Vec::new(), |mut follow_ups, message| {
            update(model, message, runtime.now())
                .into_iter()
                .for_each(|command| match perform(runtime, command) {
                    Performed::Now(answers) => follow_ups.extend(answers),
                    Performed::Later(finishing) => pending_commands.push(finishing),
                });
            match model.handover {
                Handover::Ended(_) => ControlFlow::Break(()),
                Handover::Watching
                | Handover::HandingOver { .. }
                | Handover::SettlingForShell { .. } => ControlFlow::Continue(follow_ups),
            }
        });
    match followed_up {
        ControlFlow::Break(()) => WatchContinuation::Ended,
        ControlFlow::Continue(follow_ups) => {
            deliver_messages(model, runtime, perform, pending_commands, follow_ups)
        }
    }
}

pub async fn run_screen<Runtime: ScreenRuntime, Console: Backend>(
    model: &mut Model,
    runtime: &mut Runtime,
    terminal: &mut Terminal<Console>,
) -> Result<(), RunError>
where
    RunError: From<Console::Error>,
{
    let ScreenInputs { batches, messages } = runtime.inputs()?;
    let mut batches = pin!(batches.fuse());
    let mut messages = pin!(messages.fuse());
    let mut pending_commands = FuturesUnordered::new();
    let mut watched_request = WatchedRequest::Nothing;
    let mut abandonment = pin!(pending().left_future());
    let mut projection = ProjectionCache::Stale;
    loop {
        let wanted = subscriptions(model);
        let wanted_request = WatchedRequest::from(wanted.as_slice());
        if wanted_request != watched_request {
            watched_request = wanted_request;
            abandonment.set(match &watched_request {
                WatchedRequest::Asked {
                    deadline, asker, ..
                } => runtime.abandonment(*deadline, *asker).right_future(),
                WatchedRequest::Nothing => pending().left_future(),
            });
        }
        let mut wakeup = pin!(next_wakeup(&wanted, runtime.now()));
        let arrived = poll_fn(|context| -> Poll<Result<Vec<Message>, RunError>> {
            let mut arrived: Vec<_> = ready_items(&mut pending_commands, context)
                .flatten()
                .collect();
            let delivered: Result<(), RunError> =
                ready_items(&mut batches, context).try_for_each(|batch| {
                    arrived.extend(batch?);
                    Ok(())
                });
            if let Err(error) = delivered {
                return Poll::Ready(Err(error));
            }
            arrived.extend(ready_items(&mut messages, context).take(INPUT_BATCH));
            if let WatchedRequest::Asked { file, .. } = &watched_request
                && abandonment.as_mut().poll(context).is_ready()
            {
                arrived.push(Message::PromptAbandoned(file.clone()));
                abandonment.set(pending().left_future());
            }
            if let Poll::Ready(message) = wakeup.as_mut().poll(context) {
                arrived.push(message);
            }
            if arrived.is_empty() {
                Poll::Pending
            } else {
                Poll::Ready(Ok(arrived))
            }
        })
        .await?;
        if arrived
            .iter()
            .any(|message| matches!(message, Message::Boot(_)))
        {
            projection = ProjectionCache::Stale;
        }
        let continuation = deliver_messages(
            model,
            runtime,
            &Runtime::perform,
            &pending_commands,
            arrived,
        );
        match continuation {
            WatchContinuation::Continues => {
                draw_screen(model, runtime, terminal, &mut projection)?;
            }
            WatchContinuation::Ended => return Ok(()),
        }
    }
}

fn draw_screen<Runtime: ScreenRuntime, Console: Backend>(
    model: &mut Model,
    runtime: &mut Runtime,
    terminal: &mut Terminal<Console>,
    projection: &mut ProjectionCache,
) -> Result<(), RunError>
where
    RunError: From<Console::Error>,
{
    let now = runtime.now();
    let refresh = model.console.refresh;
    let palette = model.console.look.palette;
    let ScreenView::Boot(boot_view) = view(model, projection.current(model, now), now) else {
        return Ok(());
    };
    if refresh == Refresh::Clear {
        terminal.clear()?;
    }
    let completed = terminal.draw(|canvas| {
        canvas.render_widget(boot_view, canvas.area());
        palette.fit_frame(canvas.buffer_mut());
    })?;
    if refresh == Refresh::Repaint {
        let painted = completed.buffer.clone();
        overwrite_every_cell(terminal.backend_mut(), &painted)?;
    }
    runtime.drawn();
    let _ = update(model, Message::Drawn, now);
    Ok(())
}

pub fn print_shell_summary(model: &Model, now: Duration) -> io::Result<()> {
    let unused_projection = BootProjection::default();
    let ScreenView::ShellSummary(summary) = view(model, &unused_projection, now) else {
        return Ok(());
    };
    let (columns, rows) = size()?;
    #[expect(
        clippy::disallowed_methods,
        reason = "a terminal shorter than the rows kept for the shell gets a summary of zero rows"
    )]
    let most_rows = rows.saturating_sub(ROWS_LEFT_FOR_SHELL);
    let area = Rect::new(0, 0, columns, summary.height().min(most_rows));
    let mut printed = Buffer::empty(area);
    summary.render(area, &mut printed);
    model.console.look.palette.fit_frame(&mut printed);
    let mut console = io::stdout();
    execute!(console, Clear(ClearType::All), MoveTo(0, 0))?;
    overwrite_every_cell(&mut CrosstermBackend::new(io::stdout()), &printed)?;
    execute!(console, ResetColor, MoveTo(0, area.height + 1), Show)?;
    console.flush()
}

pub(crate) fn overwrite_every_cell<Console: Backend>(
    backend: &mut Console,
    frame: &Buffer,
) -> Result<(), Console::Error> {
    backend.draw(
        frame
            .content
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.diff_option != CellDiffOption::Skip)
            .map(|(index, cell)| {
                let (column, row) = frame.pos_of(index);
                (column, row, cell)
            }),
    )?;
    backend.flush()
}
