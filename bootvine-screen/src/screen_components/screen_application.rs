use std::{fmt::Debug, hash::Hash, path::PathBuf, time::Duration};

use tracing::info;

use crate::{
    boot_model::{
        BootChange, BootProgress, BootState, ConsolePrompt, Scope, ShellReadiness,
        boot_origin::BootOrigin,
    },
    boot_view::{BootProjection, BootView, ShellHandoverSummary, console_palette::ConsoleLook},
    screen_components::{
        console_claim::{
            ConsoleClaim, Foreground, ForegroundMove, ForegroundOutcome, KernelLevel, Lending,
            MarkerPresence, OwnConsole, OwnTerminalPlacement, OwnTerminalSwitch, Refresh,
            TerminalSwitch,
        },
        handover::{DisplayManager, Handover, ShellStart, WatchEnding},
        passphrase_input::KeyPress,
        password_request::{PasswordAnswer, PasswordRequest, PromptAsker, PromptDeadline},
        prompt::{AnswerState, Prompt, QuitRequest, TypedKey},
    },
    screen_settings::{color_scheme::ColorSettings, config_file::Timing},
};

pub struct Model {
    pub boot: BootState,
    pub origin: BootOrigin,
    pub colors: ColorSettings,
    pub timing: Timing,
    pub scope: Scope,
    pub prompt: Prompt,
    pub console: ConsoleClaim,
    pub handover: Handover,
}

#[derive(Debug)]
pub enum Message {
    Boot(Vec<BootChange>),
    Tick,
    KeyPressed(KeyPress),
    PasswordRequestsListed(Vec<PasswordRequest>),
    PromptAbandoned(PathBuf),
    AnswerDelivered(PathBuf),
    AnswerUndelivered(PathBuf),
    AnswerRejected(PathBuf),
    ForegroundTaken(ForegroundOutcome),
    TerminalActivated(u16),
    OwnTerminalPlaced(OwnTerminalPlacement),
    ResumeMarker(MarkerPresence),
    ConsoleInspected {
        kernel: KernelLevel,
        look: ConsoleLook,
    },
    ConsoleOverwritten,
    OriginRead(BootOrigin),
    ShellQueryAnswered(ShellStart),
    DisplayManagerAnswered(DisplayManager),
    DeadlinePassed,
    Terminated,
    BootSourceEnded,
    ConsolePromptChanged(ConsolePrompt),
    Drawn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    TakeForeground,
    ActivateOwnTerminal,
    QuietKernel,
    InspectConsole,
    ReadOrigin,
    SendAnswer {
        file: PathBuf,
        answer: PasswordAnswer,
    },
    AskShellStarting,
    AskDisplayManagerState,
    StayInFront,
    StepAside,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Subscription {
    AbandonmentOf {
        file: PathBuf,
        deadline: PromptDeadline,
        asker: PromptAsker,
    },
    FrameTicks,
    DeadlineAt(Duration),
}

const _: () = {
    fn plain_data<Value: Clone + Eq + Debug>() {}
    fn diffable<Value: Clone + Eq + Hash + Debug>() {}
    let _ = plain_data::<Command>;
    let _ = diffable::<Subscription>;
};

pub enum ScreenView<'a> {
    Boot(BootView<'a>),
    ShellSummary(ShellHandoverSummary<'a>),
    Unchanged,
}

pub fn update(model: &mut Model, message: Message, now: Duration) -> Vec<Command> {
    match message {
        Message::Boot(changes) => apply_boot_changes(model, changes, now),
        Message::Tick | Message::AnswerUndelivered(_) => Vec::new(),
        Message::KeyPressed(key) => press_key(model, key),
        Message::PasswordRequestsListed(listed) => follow_requests(model, listed),
        Message::PromptAbandoned(file) => {
            model.prompt.abandon(&file);
            Vec::new()
        }
        Message::AnswerDelivered(file) => {
            model.prompt.mark_answer(&file, AnswerState::Sent);
            Vec::new()
        }
        Message::AnswerRejected(file) => {
            model.prompt.mark_answer(&file, AnswerState::Rejected);
            Vec::new()
        }
        Message::ForegroundTaken(outcome) => {
            model.console.foreground_taken(outcome);
            Vec::new()
        }
        Message::TerminalActivated(active) => switch_terminal(model, active),
        Message::OwnTerminalPlaced(placement) => {
            model.console.own_terminal_placed(placement);
            Vec::new()
        }
        Message::ResumeMarker(marker) => {
            model.console.marker_seen(marker);
            Vec::new()
        }
        Message::ConsoleInspected { kernel, look } => match model.console.inspected(kernel, look) {
            KernelLevel::Raised => vec![Command::QuietKernel],
            KernelLevel::Quiet | KernelLevel::Untouched => Vec::new(),
        },
        Message::ConsoleOverwritten => {
            model.console.request(Refresh::Repaint);
            Vec::new()
        }
        Message::ConsolePromptChanged(prompt) => follow_console_prompt(model, prompt),
        Message::OriginRead(origin) => {
            model.origin = origin;
            Vec::new()
        }
        Message::ShellQueryAnswered(ShellStart::Starting) => {
            info!("a shell is starting, leaving the failures above it");
            model.handover.settle_for_shell(now);
            finish_when_settled(model)
        }
        Message::ShellQueryAnswered(ShellStart::NotStarting) => {
            model.handover = Handover::Ended(WatchEnding::ViewerLeft);
            Vec::new()
        }
        Message::DisplayManagerAnswered(display_manager) => {
            display_manager_answered(model, display_manager)
        }
        Message::DeadlinePassed => deadline_passed(model, now),
        Message::Terminated => terminate(model),
        Message::BootSourceEnded => {
            model.handover = Handover::Ended(WatchEnding::BootCompleted);
            Vec::new()
        }
        Message::Drawn => {
            model.console.refresh = Refresh::Steady;
            Vec::new()
        }
    }
}

fn apply_boot_changes(model: &mut Model, changes: Vec<BootChange>, now: Duration) -> Vec<Command> {
    let phase_before = model.boot.phase;
    changes
        .into_iter()
        .for_each(|change| model.boot.apply(change));
    let origin = (model.boot.phase != phase_before).then_some(Command::ReadOrigin);
    let pending_switch = match model.console.own_terminal_switch() {
        OwnTerminalSwitch::Pending => vec![Command::ActivateOwnTerminal],
        OwnTerminalSwitch::Settled => Vec::new(),
    };
    model.handover.follow_boot(&model.boot, &model.timing, now);
    origin
        .into_iter()
        .chain(pending_switch)
        .chain([Command::InspectConsole])
        .chain(finish_when_settled(model))
        .collect()
}

fn finish_when_settled(model: &mut Model) -> Vec<Command> {
    if matches!(model.handover, Handover::SettlingForShell { .. })
        && model.boot.shell_readiness() == ShellReadiness::Settled
    {
        model.handover = Handover::Ended(WatchEnding::ShellTookOver);
        return vec![Command::StayInFront];
    }
    Vec::new()
}

fn press_key(model: &mut Model, key: KeyPress) -> Vec<Command> {
    if model.prompt.quit_request(key) == QuitRequest::Quit {
        model.handover = Handover::Ended(WatchEnding::ViewerLeft);
        return Vec::new();
    }
    match model.prompt.type_key(key) {
        TypedKey::Submitted {
            request,
            passphrase,
        } => vec![Command::SendAnswer {
            file: request.file,
            answer: PasswordAnswer {
                socket: request.socket,
                passphrase,
            },
        }],
        TypedKey::Absorbed => Vec::new(),
    }
}

fn follow_requests(model: &mut Model, listed: Vec<PasswordRequest>) -> Vec<Command> {
    if model.scope != Scope::System {
        return Vec::new();
    }
    let foreground_move = model.console.foreground_move(listed.len());
    match model.console.foreground {
        Foreground::Holding | Foreground::Switching => model.prompt.follow(listed),
        Foreground::StayingBehind => model.prompt.hide(listed),
    }
    match foreground_move {
        ForegroundMove::TakeForeground => vec![Command::TakeForeground],
        ForegroundMove::Stay => Vec::new(),
    }
}

fn follow_console_prompt(model: &mut Model, prompt: ConsolePrompt) -> Vec<Command> {
    match prompt {
        ConsolePrompt::Showing if model.console.foreground != Foreground::StayingBehind => {
            info!("another program is prompting on the console, stepping aside");
            model.console.foreground = Foreground::StayingBehind;
            vec![Command::StepAside]
        }
        ConsolePrompt::Absent
            if model.console.foreground_move(0) == ForegroundMove::TakeForeground =>
        {
            vec![Command::TakeForeground]
        }
        ConsolePrompt::Showing | ConsolePrompt::Absent => Vec::new(),
    }
}

fn leave_console_to_another_program(model: &mut Model) -> Vec<Command> {
    info!("another program took the console, leaving it there");
    model.console.foreground = Foreground::StayingBehind;
    model.handover = Handover::Ended(WatchEnding::BootCompleted);
    vec![Command::StayInFront]
}

fn switch_terminal(model: &mut Model, active: u16) -> Vec<Command> {
    if model.console.own_console == OwnConsole::Virtual(active) {
        model
            .console
            .own_terminal_placed(OwnTerminalPlacement::InFront);
        return Vec::new();
    }
    if model.console.terminal_switched(active) == TerminalSwitch::Ignored {
        return Vec::new();
    }
    match model.handover {
        Handover::Watching => vec![Command::AskDisplayManagerState],
        Handover::HandingOver { .. } => leave_console_to_another_program(model),
        Handover::SettlingForShell { .. } | Handover::Ended(_) => Vec::new(),
    }
}

fn display_manager_answered(model: &mut Model, display_manager: DisplayManager) -> Vec<Command> {
    if !matches!(
        model.handover,
        Handover::Watching | Handover::HandingOver { .. }
    ) {
        return Vec::new();
    }
    match display_manager {
        DisplayManager::Running => leave_console_to_another_program(model),
        DisplayManager::NotRunning => {
            model.console.request(Refresh::Repaint);
            vec![Command::ActivateOwnTerminal]
        }
    }
}

fn deadline_passed(model: &mut Model, now: Duration) -> Vec<Command> {
    if model
        .handover
        .deadline()
        .is_none_or(|deadline| now < deadline)
    {
        return Vec::new();
    }
    match model.handover {
        Handover::HandingOver { .. } => {
            info!("nothing took the console, switching back");
            model.handover = Handover::Ended(WatchEnding::BootCompleted);
            Vec::new()
        }
        Handover::SettlingForShell { .. } => {
            model.handover = Handover::Ended(WatchEnding::ShellTookOver);
            vec![Command::StayInFront]
        }
        Handover::Watching | Handover::Ended(_) => Vec::new(),
    }
}

fn terminate(model: &mut Model) -> Vec<Command> {
    if model.scope == Scope::System
        && model.console.foreground != Foreground::StayingBehind
        && matches!(model.console.own_console, OwnConsole::Virtual(_))
        && matches!(
            model.handover,
            Handover::Watching | Handover::HandingOver { .. }
        )
    {
        return vec![Command::AskShellStarting];
    }
    model.handover = Handover::Ended(WatchEnding::ViewerLeft);
    Vec::new()
}

#[must_use]
pub fn view<'a>(model: &'a Model, projection: &'a BootProjection, now: Duration) -> ScreenView<'a> {
    let glyphs = &model.console.look.glyphs;
    let colors = model.colors.resolved(model.console.look.palette);
    match &model.handover {
        Handover::Ended(WatchEnding::ShellTookOver) => {
            ScreenView::ShellSummary(ShellHandoverSummary {
                state: &model.boot,
                colors,
                glyphs,
                now,
                origin: &model.origin,
            })
        }
        Handover::Watching | Handover::HandingOver { .. }
            if model.console.lending != Lending::Lent =>
        {
            ScreenView::Boot(BootView {
                state: &model.boot,
                projection,
                colors,
                timing: &model.timing,
                glyphs,
                now,
                origin: &model.origin,
                password_prompt: model.prompt.view(),
            })
        }
        Handover::Watching
        | Handover::HandingOver { .. }
        | Handover::SettlingForShell { .. }
        | Handover::Ended(_) => ScreenView::Unchanged,
    }
}

#[must_use]
pub fn subscriptions(model: &Model) -> Vec<Subscription> {
    let animating = matches!(
        model.handover,
        Handover::Watching | Handover::HandingOver { .. }
    ) && model.console.lending != Lending::Lent
        && model.boot.progress() == BootProgress::InProgress;
    model
        .prompt
        .asked()
        .map(|asked| Subscription::AbandonmentOf {
            file: asked.request.file.clone(),
            deadline: asked.request.not_after,
            asker: asked.request.asker,
        })
        .into_iter()
        .chain(animating.then_some(Subscription::FrameTicks))
        .chain(model.handover.deadline().map(Subscription::DeadlineAt))
        .collect()
}
