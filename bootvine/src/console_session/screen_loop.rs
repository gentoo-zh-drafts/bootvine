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

use bootvine_screen::screen_components::{
    component::{Component, Viewed},
    console_claim::{ConsoleMessage, Refresh},
    handover::{Handover, HandoverMessage},
    password_request::{PromptAsker, PromptDeadline},
    prompt::PromptMessage,
    screen_application::{BootWatch, Command, Message, ScreenView, Subscription},
};
use crossterm::{
    cursor::{MoveTo, Show},
    execute,
    style::ResetColor,
    terminal::{Clear, ClearType, size},
};
use futures::{Stream, StreamExt, stream::FuturesUnordered};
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
    ) -> Performed<impl Future<Output = Result<Vec<Message>, RunError>> + use<Self>>;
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
    ) -> impl Future<Output = Result<(), RunError>> + use<Self>;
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
            message: Message::Handover(HandoverMessage::DeadlinePassed),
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

enum WatchContinuation {
    Continues,
    Ended,
}

fn deliver_messages<Runtime: ScreenRuntime, Finishing>(
    model: &mut BootWatch,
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
            model
                .update(message, runtime.now())
                .into_iter()
                .for_each(|command| match perform(runtime, command) {
                    Performed::Now(answers) => follow_ups.extend(answers),
                    Performed::Later(finishing) => pending_commands.push(finishing),
                });
            match model.handover_state {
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
    model: &mut BootWatch,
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
    let mut abandonments = FuturesUnordered::new();
    loop {
        let wanted = model.subscriptions();
        let wanted_request = WatchedRequest::from(wanted.as_slice());
        if wanted_request != watched_request {
            watched_request = wanted_request;
            abandonments.clear();
            if let WatchedRequest::Asked {
                deadline, asker, ..
            } = &watched_request
            {
                abandonments.push(runtime.abandonment(*deadline, *asker));
            }
        }
        let mut wakeup = pin!(next_wakeup(&wanted, runtime.now()));
        let arrived = poll_fn(|context| -> Poll<Result<Vec<Message>, RunError>> {
            let mut arrived = Vec::new();
            let mut deliver = |batch: Result<Vec<Message>, RunError>| -> Result<(), RunError> {
                arrived.extend(batch?);
                Ok(())
            };
            let commands_delivered =
                ready_items(&mut pending_commands, context).try_for_each(&mut deliver);
            let delivered = commands_delivered
                .and_then(|()| ready_items(&mut batches, context).try_for_each(&mut deliver));
            let abandoned: Result<Vec<()>, RunError> =
                ready_items(&mut abandonments, context).collect();
            let abandoned = match delivered.and(abandoned) {
                Err(error) => return Poll::Ready(Err(error)),
                Ok(abandoned) => abandoned,
            };
            arrived.extend(ready_items(&mut messages, context).take(INPUT_BATCH));
            if let WatchedRequest::Asked { file, .. } = &watched_request
                && !abandoned.is_empty()
            {
                arrived.push(Message::Prompt(PromptMessage::Abandoned(file.clone())));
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
        let continuation = deliver_messages(
            model,
            runtime,
            &Runtime::perform,
            &pending_commands,
            arrived,
        );
        match continuation {
            WatchContinuation::Continues => {
                draw_screen(model, runtime, terminal)?;
            }
            WatchContinuation::Ended => return Ok(()),
        }
    }
}

fn draw_screen<Runtime: ScreenRuntime, Console: Backend>(
    model: &mut BootWatch,
    runtime: &mut Runtime,
    terminal: &mut Terminal<Console>,
) -> Result<(), RunError>
where
    RunError: From<Console::Error>,
{
    let now = runtime.now();
    let refresh = model.console_claim.pending_refresh;
    let palette = model.console_claim.console_look.console_palette;
    let ScreenView::Boot(boot_view) = model.view(now) else {
        return Ok(());
    };
    if refresh == Refresh::Clear {
        terminal.clear()?;
    }
    let completed = terminal.draw(|canvas| boot_view.paint(palette, canvas.buffer_mut()))?;
    if refresh == Refresh::Repaint {
        let painted = completed.buffer.clone();
        overwrite_every_cell(terminal.backend_mut(), &painted)?;
    }
    runtime.drawn();
    let _ = model.update(Message::Console(ConsoleMessage::Drawn), now);
    Ok(())
}

pub fn print_shell_summary(model: &BootWatch, now: Duration) -> io::Result<()> {
    let ScreenView::ShellSummary(summary) = model.view(now) else {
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
    model
        .console_claim
        .console_look
        .console_palette
        .fit_frame(&mut printed);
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
