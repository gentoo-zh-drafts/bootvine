use std::{collections::HashMap, time::Duration};

use super::{
    ActiveState, Activity, BootJobs, BootProgress, DisplayHandoff, FailedUnit, FailureCause,
    FailureExplanation, FailureKind, FinishedRun, FinishedStage, JobKind, JobResult, JobTracking,
    JournalLines, ManagerVocabulary, Outcome, PendingJob, PendingRun, Phase, Progress, Root,
    RunDeadline, RunEnding, RunOutcome, ShellJob, ShellReadiness, Tally, TransitionTime, UnitFacts,
    UnitKind, UnitRecord, unit_facts::display_label,
};

impl UnitRecord {
    fn transition_started(&self, kind: JobKind) -> TransitionTime {
        match kind {
            JobKind::TakesDown => self.activity.active_exit,
            JobKind::BringsUp | JobKind::Unknown => self.activity.inactive_exit,
        }
    }

    pub(super) fn pending_run(&self, job: PendingJob) -> PendingRun {
        match self.activity.state {
            ActiveState::Activating | ActiveState::Deactivating | ActiveState::Reloading => {
                PendingRun::RunningSince(match self.transition_started(job.kind) {
                    TransitionTime::At(started_at) => started_at,
                    TransitionTime::Unreported => job.queued_at,
                })
            }
            ActiveState::Failed => PendingRun::FailedWhileQueued,
            ActiveState::Unknown | ActiveState::Active | ActiveState::Inactive => {
                PendingRun::Waiting
            }
        }
    }

    pub(super) fn run_deadline(&self, job: PendingJob, since: Duration) -> RunDeadline {
        let timeouts = self.facts.timeouts;
        let transition = match job.kind {
            JobKind::TakesDown => timeouts.stop,
            JobKind::BringsUp | JobKind::Unknown => timeouts.start,
        };
        transition
            .deadline_from(since)
            .min(timeouts.job_running.deadline_from(since))
            .min(timeouts.job.deadline_from(job.queued_at))
    }
}

impl BootJobs {
    #[must_use]
    pub fn new(phase: Phase, vocabulary: &ManagerVocabulary) -> Self {
        let handoff = match phase {
            Phase::Initrd | Phase::Host => DisplayHandoff::ToUnit(vocabulary.handoff_unit.clone()),
            Phase::User | Phase::Shutdown => DisplayHandoff::NotExpected,
        };
        Self {
            phase,
            origin: Duration::ZERO,
            root: Root::Unresolved,
            failed: Vec::new(),
            finished_stages: Vec::new(),
            finished_runs: Vec::new(),
            handoff,
            run_ending: RunEnding::Ongoing,
            milestone_targets: vocabulary.milestones_for(phase),
            shell_units: vocabulary.shell_units.clone(),
            shutdown_successor: vocabulary.shutdown_successor.clone(),
            units: HashMap::new(),
            jobs: HashMap::new(),
            latest_report: Duration::ZERO,
        }
    }

    pub fn set_root(&mut self, root: String) {
        if self.phase == Phase::User && !self.milestone_targets.contains(&root) {
            self.milestone_targets.push(root.clone());
        }
        if self.root.unit() != Some(&root) {
            self.root = Root::Awaiting(root);
        }
    }

    pub fn track_unit(&mut self, facts: UnitFacts, activity: Activity) {
        let record = self
            .units
            .entry(facts.name.clone())
            .or_insert_with(|| UnitRecord {
                facts: facts.clone(),
                activity: Activity::default(),
                progress: Progress::Untouched,
            });
        record.facts = facts;
        record.activity = record.activity.merge(activity);
        self.latest_report = activity
            .reported_times()
            .fold(self.latest_report, Duration::max);
    }

    pub fn update_activity(&mut self, unit: &str, activity: Activity) {
        let Some(record) = self.units.get_mut(unit) else {
            return;
        };
        record.activity = record.activity.merge(activity);
        self.latest_report = activity
            .reported_times()
            .fold(self.latest_report, Duration::max);
        if activity.state == ActiveState::Failed {
            let label = display_label(&record.facts);
            self.record_failure(unit, label, FailureKind::Broke);
        }
    }

    fn record_failure(&mut self, unit: &str, label: String, kind: FailureKind) {
        match self.failed.iter_mut().find(|failed| failed.unit == unit) {
            Some(known) if kind != FailureKind::Broke => known.kind = kind,
            Some(_) => {}
            None => self.failed.push(FailedUnit {
                unit: unit.to_owned(),
                label,
                kind,
                explanation: FailureExplanation::Unexplained,
            }),
        }
    }

    pub fn reason_failure(&mut self, unit: &str, reason: String) {
        if let Some(failed) = self.failed.iter_mut().find(|failed| {
            failed.unit == unit && failed.explanation == FailureExplanation::Unexplained
        }) {
            failed.explanation = FailureExplanation::Reasoned(reason);
        }
    }

    pub fn explain_failure(&mut self, unit: &str, cause: FailureCause) {
        if let Some(failed) = self.failed.iter_mut().find(|failed| failed.unit == unit) {
            failed.explanation = FailureExplanation::Explained(cause);
        }
    }

    #[must_use]
    pub fn shell_job(&self) -> ShellJob {
        if self
            .jobs
            .values()
            .any(|unit| self.shell_units.contains(unit))
        {
            ShellJob::Queued
        } else {
            ShellJob::NotQueued
        }
    }

    #[must_use]
    pub fn journal_lines(&self) -> JournalLines {
        if self.failed.iter().any(|failed| {
            failed.kind != FailureKind::DependencyFailed
                && !matches!(failed.explanation, FailureExplanation::Explained(_))
        }) {
            JournalLines::Awaited
        } else {
            JournalLines::Complete
        }
    }

    #[must_use]
    pub fn shell_readiness(&self) -> ShellReadiness {
        match (self.shell_job(), self.journal_lines()) {
            (ShellJob::Queued, JournalLines::Complete) => ShellReadiness::Settled,
            (ShellJob::NotQueued, _) | (_, JournalLines::Awaited) => ShellReadiness::Waiting,
        }
    }

    pub fn queue_job(&mut self, id: u32, unit: &str, kind: JobKind, at: Duration) {
        if self.enqueue(id, unit, kind, at) == JobTracking::Tracked
            && kind == JobKind::BringsUp
            && self.root == Root::Awaiting(unit.to_owned())
        {
            self.root = Root::Queued(unit.to_owned());
        }
    }

    fn enqueue(&mut self, id: u32, unit: &str, kind: JobKind, at: Duration) -> JobTracking {
        if let Some(tracked) = self.jobs.get(&id) {
            return if tracked == unit {
                JobTracking::Tracked
            } else {
                JobTracking::IdTaken
            };
        }
        let Some(record) = self.units.get_mut(unit) else {
            return JobTracking::UnknownUnit;
        };
        record.progress = Progress::Pending(PendingJob {
            id,
            queued_at: at,
            kind,
        });
        self.latest_report = self.latest_report.max(at);
        self.jobs.insert(id, unit.to_owned());
        JobTracking::Tracked
    }

    pub fn finish_job(&mut self, id: u32, result: JobResult, at: Duration) {
        self.latest_report = self.latest_report.max(at);
        let Some(unit) = self.jobs.remove(&id) else {
            return;
        };
        let Some(label) = self
            .units
            .get(&unit)
            .map(|record| display_label(&record.facts))
        else {
            return;
        };
        let outcome = match result {
            JobResult::Done => Outcome::Succeeded { at },
            JobResult::Skipped | JobResult::Canceled | JobResult::Collected => Outcome::Abandoned,
            JobResult::Failed => Outcome::Failed(FailureKind::Broke),
            JobResult::Timeout => Outcome::Failed(FailureKind::TimedOut),
            JobResult::Dependency => Outcome::Failed(FailureKind::DependencyFailed),
        };
        if let Outcome::Failed(kind) = outcome {
            self.record_failure(&unit, label.clone(), kind);
        }
        let Some(record) = self.units.get_mut(&unit) else {
            return;
        };
        let job = match record.progress {
            Progress::Pending(job) if job.id == id => job,
            _ => return,
        };
        record.progress = Progress::Finished(outcome);
        if let TransitionTime::At(started_at) = record.transition_started(job.kind)
            && job.kind != JobKind::Unknown
            && (self.origin..=at).contains(&started_at)
            && record.facts.kind != UnitKind::Target
        {
            self.finished_runs.push(FinishedRun {
                label,
                started_at,
                finished_at: at,
                outcome: match outcome {
                    Outcome::Failed(_) => RunOutcome::Failed,
                    Outcome::Succeeded { .. } | Outcome::Abandoned => RunOutcome::Ended,
                },
            });
        }
    }

    pub fn switch_root(&mut self, at: Duration) {
        let at = at.max(self.origin);
        self.latest_report = self.latest_report.max(at);
        let finished_here = self
            .units
            .values()
            .filter(|record| matches!(record.progress, Progress::Finished(_)))
            .count();
        self.finished_stages.push(FinishedStage {
            label: Phase::Initrd.label(),
            finished_units: finished_here,
            failed_units: self
                .units
                .values()
                .filter(|record| matches!(record.progress, Progress::Finished(Outcome::Failed(_))))
                .count(),
            started_at: self.origin,
            reached_at: at,
        });
        self.phase = Phase::Host;
        self.root = Root::Unresolved;
        self.units.clear();
        self.jobs.clear();
    }

    pub fn forget_jobs(&mut self) {
        self.jobs.clear();
        self.units
            .values_mut()
            .filter(|record| matches!(record.progress, Progress::Pending(_)))
            .for_each(|record| record.progress = Progress::Untouched);
    }

    #[must_use]
    pub fn progress(&self) -> BootProgress {
        let (Phase::Host | Phase::User) = self.phase else {
            return BootProgress::InProgress;
        };
        let root_finished = matches!(
            &self.root,
            Root::Queued(root)
                if self
                    .units
                    .get(root)
                    .is_some_and(|record| matches!(record.progress, Progress::Finished(_)))
        );
        if self.run_ending == RunEnding::BootFinished || root_finished {
            BootProgress::Finished
        } else {
            BootProgress::InProgress
        }
    }

    #[must_use]
    pub fn started_display_manager(&self) -> Option<&str> {
        let DisplayHandoff::ToUnit(unit) = &self.handoff else {
            return None;
        };
        match self.units.get(unit)?.activity.state {
            ActiveState::Unknown | ActiveState::Inactive => None,
            ActiveState::Activating
            | ActiveState::Active
            | ActiveState::Deactivating
            | ActiveState::Reloading
            | ActiveState::Failed => Some(unit),
        }
    }

    #[must_use]
    pub fn tally(&self) -> Tally {
        let carried = Tally {
            done: self
                .finished_stages
                .iter()
                .map(|stage| stage.finished_units)
                .sum(),
            failed: self.failed.len(),
            ..Tally::default()
        };
        self.units.values().fold(carried, |mut tally, record| {
            match record.progress {
                Progress::Pending(job) => match record.pending_run(job) {
                    PendingRun::RunningSince(_) => tally.running += 1,
                    PendingRun::Waiting => tally.waiting += 1,
                    PendingRun::FailedWhileQueued => {}
                },
                Progress::Finished(Outcome::Succeeded { .. } | Outcome::Abandoned) => {
                    tally.done += 1;
                }
                Progress::Finished(Outcome::Failed(_)) | Progress::Untouched => {}
            }
            tally
        })
    }
}
