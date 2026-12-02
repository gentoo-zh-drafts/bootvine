use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    env,
    future::ready,
    iter::once,
    mem,
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

use bootvine::console_session::{
    monotonic_clock::monotonic_now,
    run_error::RunError,
    screen_loop::{Performed, ScreenRuntime, run_screen},
    stream_sources::{frame_inputs, key_inputs},
};
use bootvine_screen::{
    boot_model::{
        ActiveState, Activity, BootChange, BootState, FailureCause, JobKind, JobResult, Phase,
        Scope, TimeLimit, TransitionTime, UnitDescription, UnitFacts, UnitTimeouts,
        boot_origin::{BootOrigin, OriginDetail},
    },
    boot_view::console_palette::{ConsoleLook, ConsolePalette},
    screen_components::{
        console_claim::{ConsoleClaim, Foreground, MarkerPresence, OwnConsole},
        handover::{Handover, WatchEnding},
        password_request::{
            PasswordRequest, PromptAsker, PromptDeadline, RequestHint, TypingDisplay,
        },
        prompt::Prompt,
        screen_application::{Command, Message, Model, Subscription},
    },
    screen_settings::{color_scheme::ColorChoice, config_file::Timing, font_glyphs::Glyphs},
};
use bootvine_systemd_link::{systemd_unit_facts, systemd_vocabulary};
use futures::{FutureExt, StreamExt, stream, stream::LocalBoxStream};
use ratatui::DefaultTerminal;
use tokio::{
    runtime::Builder,
    time::{interval, sleep},
};

const FINAL_FRAME: Duration = Duration::from_secs(3);
const FRAME_TICK: Duration = Duration::from_millis(16);

pub const DEMO_PASSPHRASE: &str = "demo";
const DEMO_PASSPHRASE_HINT: &str = "This demo unlocks with the passphrase \"demo\"";

#[derive(Clone, Copy)]
pub struct ScriptedFailure {
    pub reason: &'static str,
    pub log_lines: &'static [&'static str],
}

#[derive(Clone, Copy)]
enum StepEnding {
    Succeeds,
    Fails(ScriptedFailure),
}

#[derive(Clone, Copy)]
enum StepGate {
    Immediate,
    Passphrase { message: &'static str },
}

pub struct Step {
    unit: &'static str,
    after: &'static [&'static str],
    work: Duration,
    ending: StepEnding,
    direction: JobKind,
    gate: StepGate,
    timeout: TimeLimit,
}

impl Step {
    #[must_use]
    pub const fn timing_out_after(self, limit: Duration) -> Self {
        Self {
            timeout: TimeLimit::Within(limit),
            ..self
        }
    }
}

#[must_use]
pub const fn step(unit: &'static str, after: &'static [&'static str], work: Duration) -> Step {
    Step {
        unit,
        after,
        work,
        ending: StepEnding::Succeeds,
        direction: JobKind::BringsUp,
        gate: StepGate::Immediate,
        timeout: TimeLimit::Unlimited,
    }
}

#[must_use]
pub const fn failing(
    unit: &'static str,
    after: &'static [&'static str],
    work: Duration,
    failure: ScriptedFailure,
) -> Step {
    Step {
        ending: StepEnding::Fails(failure),
        ..step(unit, after, work)
    }
}

#[must_use]
pub const fn stopping(unit: &'static str, after: &'static [&'static str], work: Duration) -> Step {
    Step {
        direction: JobKind::TakesDown,
        ..step(unit, after, work)
    }
}

#[must_use]
pub const fn unlocking(
    unit: &'static str,
    after: &'static [&'static str],
    message: &'static str,
    key_derivation: Duration,
) -> Step {
    Step {
        gate: StepGate::Passphrase { message },
        ..step(unit, after, key_derivation)
    }
}

pub struct Scenario {
    pub phase: Phase,
    pub steps: &'static [Step],
    pub after_switch_root: &'static [Step],
    pub describe: fn(&str) -> Option<&'static str>,
}

struct ScriptedJob {
    id: u32,
    step: &'static Step,
}

impl ScriptedJob {
    fn facts(&self, steps: &[Step], describe: fn(&str) -> Option<&'static str>) -> UnitFacts {
        let is_stopping = |unit: &&str| {
            steps
                .iter()
                .any(|step| step.unit == *unit && step.direction == JobKind::TakesDown)
        };
        let (before, after): (Vec<&str>, Vec<&str>) =
            self.step.after.iter().copied().partition(is_stopping);
        systemd_unit_facts(
            self.step.unit.to_owned(),
            describe(self.step.unit).map_or(UnitDescription::Missing, |description| {
                UnitDescription::Text(description.to_owned())
            }),
            after.into_iter().map(ToString::to_string).collect(),
            before.into_iter().map(ToString::to_string).collect(),
            UnitTimeouts {
                job_running: self.step.timeout,
                ..UnitTimeouts::default()
            },
        )
    }

    fn outcome(&self) -> JobResult {
        match self.step.ending {
            StepEnding::Fails(_) => JobResult::Failed,
            StepEnding::Succeeds => JobResult::Done,
        }
    }

    fn explanation(&self) -> Option<BootChange> {
        let StepEnding::Fails(failure) = self.step.ending else {
            return None;
        };
        Some(BootChange::ExplainFailure {
            unit: self.step.unit.to_owned(),
            cause: FailureCause {
                reason: failure.reason.to_owned(),
                log_lines: failure.log_lines.iter().map(ToString::to_string).collect(),
            },
        })
    }

    fn initial_activity(&self) -> Activity {
        Activity {
            state: match self.step.direction {
                JobKind::TakesDown => ActiveState::Active,
                JobKind::BringsUp | JobKind::Unknown => ActiveState::Unknown,
            },
            ..Activity::default()
        }
    }

    fn started_activity(&self, now: Duration) -> Activity {
        match self.step.direction {
            JobKind::TakesDown => Activity {
                state: ActiveState::Deactivating,
                active_exit: TransitionTime::At(now),
                ..Activity::default()
            },
            JobKind::BringsUp | JobKind::Unknown => Activity {
                state: ActiveState::Activating,
                inactive_exit: TransitionTime::At(now),
                ..Activity::default()
            },
        }
    }

    fn settled_activity(&self, now: Duration) -> Activity {
        Activity {
            state: match (self.step.ending, self.step.direction) {
                (StepEnding::Fails(_), _) => ActiveState::Failed,
                (StepEnding::Succeeds, JobKind::TakesDown) => ActiveState::Inactive,
                (StepEnding::Succeeds, JobKind::BringsUp | JobKind::Unknown) => ActiveState::Active,
            },
            active_enter: match self.step.direction {
                JobKind::TakesDown => TransitionTime::Unreported,
                JobKind::BringsUp | JobKind::Unknown => TransitionTime::At(now),
            },
            ..Activity::default()
        }
    }
}

struct Script {
    steps: &'static [Step],
    jobs: Vec<ScriptedJob>,
    started: HashMap<&'static str, Duration>,
    finished: HashSet<&'static str>,
    passphrase_check: PassphraseCheck,
}

#[derive(Clone, Copy)]
enum PassphraseCheck {
    NotSubmitted,
    Accepted { checked_at: Duration },
    Rejected { checked_at: Duration },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnswerVerdict {
    Rejected,
    NotRejected,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScriptedJobState {
    Blocked,
    Ready,
    Running,
    Due,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScriptProgress {
    Running,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ListedPrompt {
    Asking(PasswordRequest),
    Nothing,
}

struct AskingStep {
    step: &'static Step,
    message: &'static str,
}

impl Script {
    fn begin(steps: &'static [Step], first_job: u32) -> Self {
        Self {
            steps,
            jobs: steps
                .iter()
                .zip(first_job..)
                .map(|(step, id)| ScriptedJob { id, step })
                .collect(),
            started: HashMap::new(),
            finished: HashSet::new(),
            passphrase_check: PassphraseCheck::NotSubmitted,
        }
    }

    fn opening_changes(
        &self,
        describe: fn(&str) -> Option<&'static str>,
        now: Duration,
    ) -> Vec<BootChange> {
        once(BootChange::SetRoot(self.steps[0].unit.to_owned()))
            .chain(self.jobs.iter().map(|job| BootChange::TrackUnit {
                facts: job.facts(self.steps, describe),
                activity: job.initial_activity(),
            }))
            .chain(self.jobs.iter().map(|job| BootChange::QueueJob {
                id: job.id,
                unit: job.step.unit.to_owned(),
                kind: job.step.direction,
                at: now,
            }))
            .collect()
    }

    fn asking_step(&self) -> Option<AskingStep> {
        self.jobs
            .iter()
            .map(|job| job.step)
            .filter(|step| {
                self.started.contains_key(step.unit) && !self.finished.contains(step.unit)
            })
            .find_map(|step| match step.gate {
                StepGate::Passphrase { message } => Some(AskingStep { step, message }),
                StepGate::Immediate => None,
            })
    }

    fn answer_verdict(&self, now: Duration) -> AnswerVerdict {
        match self.passphrase_check {
            PassphraseCheck::Rejected { checked_at } if now >= checked_at => {
                AnswerVerdict::Rejected
            }
            PassphraseCheck::NotSubmitted
            | PassphraseCheck::Accepted { .. }
            | PassphraseCheck::Rejected { .. } => AnswerVerdict::NotRejected,
        }
    }

    fn asked_request(&self) -> ListedPrompt {
        let Some(asking) = self.asking_step() else {
            return ListedPrompt::Nothing;
        };
        ListedPrompt::Asking(PasswordRequest {
            file: PathBuf::from(asking.step.unit),
            message: asking.message.to_owned(),
            socket: PathBuf::new(),
            typing_display: TypingDisplay::Masked,
            not_after: PromptDeadline::Never,
            asker: PromptAsker::Unnamed,
            hint: RequestHint::Shown(DEMO_PASSPHRASE_HINT.to_owned()),
        })
    }

    fn answer(&mut self, submitted: &str, now: Duration) {
        let Some(asking) = self.asking_step() else {
            return;
        };
        let checked_at = now + asking.step.work;
        self.passphrase_check = if submitted == DEMO_PASSPHRASE {
            PassphraseCheck::Accepted { checked_at }
        } else {
            PassphraseCheck::Rejected { checked_at }
        };
    }

    fn progress(&self) -> ScriptProgress {
        if self.finished.len() == self.jobs.len() {
            ScriptProgress::Finished
        } else {
            ScriptProgress::Running
        }
    }

    fn job_state(&self, job: &ScriptedJob, now: Duration) -> ScriptedJobState {
        if self.finished.contains(job.step.unit) {
            return ScriptedJobState::Finished;
        }
        let Some(started_at) = self.started.get(job.step.unit) else {
            let unblocked = job
                .step
                .after
                .iter()
                .all(|dependency| self.finished.contains(dependency));
            return if unblocked {
                ScriptedJobState::Ready
            } else {
                ScriptedJobState::Blocked
            };
        };
        match (job.step.gate, self.passphrase_check) {
            (StepGate::Immediate, _) if now >= *started_at + job.step.work => ScriptedJobState::Due,
            (StepGate::Passphrase { .. }, PassphraseCheck::Accepted { checked_at })
                if now >= checked_at =>
            {
                ScriptedJobState::Due
            }
            (StepGate::Immediate | StepGate::Passphrase { .. }, _) => ScriptedJobState::Running,
        }
    }

    fn advance(&mut self, now: Duration) -> Vec<BootChange> {
        let starting: HashSet<&'static str> = self
            .jobs
            .iter()
            .filter(|job| self.job_state(job, now) == ScriptedJobState::Ready)
            .map(|job| job.step.unit)
            .collect();
        starting.iter().for_each(|unit| {
            self.started.insert(unit, now);
        });
        let due: HashSet<&'static str> = self
            .jobs
            .iter()
            .filter(|job| self.job_state(job, now) == ScriptedJobState::Due)
            .map(|job| job.step.unit)
            .collect();
        let changes = self
            .jobs
            .iter()
            .filter(|job| starting.contains(job.step.unit))
            .map(|job| BootChange::UpdateActivity {
                unit: job.step.unit.to_owned(),
                activity: job.started_activity(now),
            })
            .chain(
                self.jobs
                    .iter()
                    .filter(|job| due.contains(job.step.unit))
                    .flat_map(|job| {
                        [
                            BootChange::UpdateActivity {
                                unit: job.step.unit.to_owned(),
                                activity: job.settled_activity(now),
                            },
                            BootChange::FinishJob {
                                id: job.id,
                                result: job.outcome(),
                                at: now,
                            },
                        ]
                        .into_iter()
                        .chain(job.explanation())
                    }),
            )
            .collect();
        self.finished.extend(due);
        changes
    }
}

struct DemoBoot {
    script: Script,
    describe: fn(&str) -> Option<&'static str>,
    next_stage: &'static [Step],
    settled: SettledState,
    listed: ListedPrompt,
    rejection_report: RejectionReport,
}

#[derive(Clone, Copy)]
enum SettledState {
    Running,
    SettledAt(Duration),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RejectionReport {
    Pending,
    Reported,
}

impl DemoBoot {
    fn enter_next_stage(&mut self, now: Duration) -> Vec<BootChange> {
        if self.script.progress() == ScriptProgress::Running || self.next_stage.is_empty() {
            return Vec::new();
        }
        self.script = Script::begin(mem::take(&mut self.next_stage), 1000);
        once(BootChange::SwitchRoot { at: now })
            .chain(self.script.opening_changes(self.describe, now))
            .collect()
    }

    fn advance(&mut self, now: Duration) -> Vec<Message<RunError>> {
        let changes: Vec<BootChange> = self
            .script
            .advance(now)
            .into_iter()
            .chain(self.enter_next_stage(now))
            .collect();
        let asked = self.script.asked_request();
        let listing = if asked == self.listed {
            Vec::new()
        } else {
            self.listed = asked;
            vec![Message::PasswordRequestsListed(match &self.listed {
                ListedPrompt::Asking(request) => vec![request.clone()],
                ListedPrompt::Nothing => Vec::new(),
            })]
        };
        let rejection = match (
            self.script.answer_verdict(now),
            self.rejection_report,
            &self.listed,
        ) {
            (AnswerVerdict::Rejected, RejectionReport::Pending, ListedPrompt::Asking(request)) => {
                self.rejection_report = RejectionReport::Reported;
                vec![Message::AnswerRejected(request.file.clone())]
            }
            _ => Vec::new(),
        };
        let boot_changes = if changes.is_empty() {
            Vec::new()
        } else {
            vec![Message::Boot(changes)]
        };
        boot_changes
            .into_iter()
            .chain(listing)
            .chain(rejection)
            .chain(self.ending(now))
            .collect()
    }

    fn ending(&mut self, now: Duration) -> Vec<Message<RunError>> {
        match (self.script.progress(), self.settled) {
            (ScriptProgress::Running, _) => Vec::new(),
            (ScriptProgress::Finished, SettledState::Running) => {
                self.settled = SettledState::SettledAt(now);
                Vec::new()
            }
            (ScriptProgress::Finished, SettledState::SettledAt(settled_at)) => {
                let shown_for = now
                    .checked_sub(settled_at)
                    .expect("frame times only move forward");
                if shown_for >= FINAL_FRAME {
                    vec![Message::BootSourceEnded]
                } else {
                    Vec::new()
                }
            }
        }
    }
}

struct DemoRuntime {
    boot: Rc<RefCell<DemoBoot>>,
    epoch: Duration,
}

fn demo_now(epoch: Duration) -> Duration {
    monotonic_now()
        .checked_sub(epoch)
        .expect("the demo clock starts before its first frame")
}

impl ScreenRuntime for DemoRuntime {
    fn perform(&mut self, command: Command) -> Performed {
        Performed::Now(match command {
            Command::SendAnswer { file, answer } => {
                let mut boot = self.boot.borrow_mut();
                boot.script
                    .answer(answer.passphrase.expose(), demo_now(self.epoch));
                boot.rejection_report = RejectionReport::Pending;
                vec![Message::AnswerDelivered(file)]
            }
            Command::ReadOrigin => vec![Message::OriginRead(demo_origin())],
            Command::TakeForeground
            | Command::ActivateOwnTerminal
            | Command::QuietKernel
            | Command::InspectConsole
            | Command::AskShellStarting
            | Command::AskDisplayManagerState
            | Command::StayInFront
            | Command::StepAside => Vec::new(),
        })
    }

    fn subscribe(
        &mut self,
        subscription: &Subscription,
    ) -> LocalBoxStream<'static, Message<RunError>> {
        let epoch = self.epoch;
        match subscription {
            Subscription::BootFeed => {
                let boot = Rc::clone(&self.boot);
                let mut ticks = interval(FRAME_TICK);
                stream::poll_fn(move |context| ticks.poll_tick(context).map(|_| Some(())))
                    .flat_map(move |()| stream::iter(boot.borrow_mut().advance(demo_now(epoch))))
                    .boxed_local()
            }
            Subscription::Keys => match key_inputs() {
                Ok(keys) => keys.boxed_local(),
                Err(error) => stream::once(async move { Message::Failed(RunError::from(error)) })
                    .boxed_local(),
            },
            Subscription::FrameTicks => frame_inputs().boxed_local(),
            Subscription::DeadlineAt(deadline) => {
                let passing = match deadline.checked_sub(demo_now(epoch)) {
                    Some(remaining) => sleep(remaining).left_future(),
                    None => ready(()).right_future(),
                };
                stream::once(passing.map(|()| Message::DeadlinePassed)).boxed_local()
            }
            Subscription::Termination
            | Subscription::PasswordRequests
            | Subscription::ConsolePrompts
            | Subscription::AbandonmentOf { .. }
            | Subscription::TerminalSwitches
            | Subscription::ResumeMarker
            | Subscription::ConsoleWrites => stream::pending().boxed_local(),
        }
    }

    fn now(&self) -> Duration {
        demo_now(self.epoch)
    }
}

fn demo_origin() -> BootOrigin {
    BootOrigin {
        host: "demo".to_owned(),
        system: OriginDetail::Known("NixOS 26.11.20261007.39ad350".to_owned()),
        generation: OriginDetail::Known("42".to_owned()),
        kernel: "Linux 7.2.9".to_owned(),
    }
}

const NERD_FONT_ARGUMENT: &str = "--nerd-font";
const TERMINUS_CONSOLE_GLYPHS: &str =
    "•‼←↑→↓↔↕↨√∟≈≤≥⌂⌠⌡─│┌┐└┘├┤┬┴┼═║╒╔╗╘╙╚╛╝╞╟╠╡╣╦╧╨╩╪╬▀▄█▌▐░▒▓■▬▲▶►▼◀◄◆○◘◙☺☻☼♀♂♠♣♥♦♪♫♬·";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DemoFont {
    NerdFont,
    TerminusConsole,
}

impl DemoFont {
    fn from_arguments() -> Self {
        if env::args().any(|argument| argument == NERD_FONT_ARGUMENT) {
            Self::NerdFont
        } else {
            Self::TerminusConsole
        }
    }

    fn console_look(self) -> ConsoleLook {
        match self {
            Self::NerdFont => ConsoleLook {
                glyphs: Glyphs::fitting(|_| true),
                palette: ConsolePalette::TrueColorTerminal,
            },
            Self::TerminusConsole => ConsoleLook {
                glyphs: Glyphs::fitting(|symbol| {
                    symbol.is_ascii() || TERMINUS_CONSOLE_GLYPHS.contains(symbol)
                }),
                palette: ConsolePalette::SixteenColorVt,
            },
        }
    }
}

async fn play_scenario(
    terminal: &mut DefaultTerminal,
    scenario: &Scenario,
) -> Result<(), RunError> {
    let script = Script::begin(scenario.steps, 1);
    let mut boot = BootState::new(scenario.phase, &systemd_vocabulary());
    script
        .opening_changes(scenario.describe, Duration::ZERO)
        .into_iter()
        .for_each(|change| boot.apply(change));
    let mut model = Model {
        boot,
        origin: demo_origin(),
        colors: ColorChoice::Automatic,
        timing: Timing {
            keep_final_frame_for: FINAL_FRAME,
            ..Timing::default()
        },
        scope: Scope::System,
        prompt: Prompt::default(),
        console: ConsoleClaim::new(
            OwnConsole::Elsewhere,
            Foreground::Holding,
            MarkerPresence::Absent,
            DemoFont::from_arguments().console_look(),
        ),
        handover: Handover::Watching,
    };
    let mut runtime = DemoRuntime {
        boot: Rc::new(RefCell::new(DemoBoot {
            script,
            describe: scenario.describe,
            next_stage: scenario.after_switch_root,
            settled: SettledState::Running,
            listed: ListedPrompt::Nothing,
            rejection_report: RejectionReport::Pending,
        })),
        epoch: monotonic_now(),
    };
    run_screen(&mut model, &mut runtime, terminal).await?;
    match model.handover {
        Handover::Ended(WatchEnding::Failed(error)) => Err(error),
        Handover::Ended(_)
        | Handover::Watching
        | Handover::HandingOver { .. }
        | Handover::SettlingForShell { .. } => Ok(()),
    }
}

pub fn play(terminal: &mut DefaultTerminal, scenario: &Scenario) -> Result<(), RunError> {
    Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()?
        .block_on(play_scenario(terminal, scenario))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_DERIVATION: Duration = Duration::from_millis(500);
    const UNLOCK_ONLY: &[Step] = &[unlocking(
        "systemd-cryptsetup@root.service",
        &[],
        "Please enter passphrase for disk root:",
        KEY_DERIVATION,
    )];

    fn asking_demo() -> Script {
        let mut script = Script::begin(UNLOCK_ONLY, 1);
        script.advance(Duration::ZERO);
        script
    }

    #[test]
    fn the_hint_names_the_demo_passphrase() {
        assert!(DEMO_PASSPHRASE_HINT.contains(&format!("\"{DEMO_PASSPHRASE}\"")));
    }

    #[test]
    fn a_wrong_answer_is_checked_then_called_out() {
        let mut script = asking_demo();
        let ListedPrompt::Asking(asked) = script.asked_request() else {
            panic!("the demo asks for its passphrase");
        };
        assert_eq!(
            asked.hint,
            RequestHint::Shown(DEMO_PASSPHRASE_HINT.to_owned())
        );
        assert_eq!(
            script.answer_verdict(Duration::ZERO),
            AnswerVerdict::NotRejected
        );
        script.answer("wrong", Duration::ZERO);
        assert_eq!(
            script.answer_verdict(KEY_DERIVATION / 2),
            AnswerVerdict::NotRejected
        );
        assert_eq!(
            script.answer_verdict(KEY_DERIVATION),
            AnswerVerdict::Rejected
        );
    }

    #[test]
    fn the_right_answer_unlocks_and_closes_the_prompt() {
        let mut script = asking_demo();
        script.answer(DEMO_PASSPHRASE, Duration::ZERO);
        script.advance(KEY_DERIVATION);
        assert_eq!(script.progress(), ScriptProgress::Finished);
        assert_eq!(script.asked_request(), ListedPrompt::Nothing);
    }
}
