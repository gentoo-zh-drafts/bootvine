use std::time::Duration;

use super::{
    Activity, BootState, DisplayHandoff, FailureCause, JobKind, JobResult, RunEnding, UnitFacts,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BootChange {
    TrackUnit {
        facts: UnitFacts,
        activity: Activity,
    },
    UpdateActivity {
        unit: String,
        activity: Activity,
    },
    QueueJob {
        id: u32,
        unit: String,
        kind: JobKind,
        at: Duration,
    },
    FinishJob {
        id: u32,
        result: JobResult,
        at: Duration,
    },
    ReasonFailure {
        unit: String,
        reason: String,
    },
    ExplainFailure {
        unit: String,
        cause: FailureCause,
    },
    SetRoot(String),
    SetHandoff(String),
    SetOrigin(Duration),
    SwitchRoot {
        at: Duration,
    },
    ForgetJobs,
    ManagerExited {
        at: Duration,
    },
    BootFinished,
}

impl BootState {
    pub fn apply(&mut self, change: BootChange) {
        match change {
            BootChange::TrackUnit { facts, activity } => self.track_unit(facts, activity),
            BootChange::UpdateActivity { unit, activity } => self.update_activity(&unit, activity),
            BootChange::QueueJob { id, unit, kind, at } => self.queue_job(id, &unit, kind, at),
            BootChange::FinishJob { id, result, at } => self.finish_job(id, result, at),
            BootChange::ReasonFailure { unit, reason } => self.reason_failure(&unit, reason),
            BootChange::ExplainFailure { unit, cause } => self.explain_failure(&unit, cause),
            BootChange::SetRoot(root) => self.set_root(root),
            BootChange::SetHandoff(unit) => {
                if let DisplayHandoff::ToUnit(handoff_unit) = &mut self.handoff {
                    *handoff_unit = unit;
                }
            }
            BootChange::SetOrigin(origin) => self.origin = origin,
            BootChange::SwitchRoot { at } => self.switch_root(at),
            BootChange::ForgetJobs => self.forget_jobs(),
            BootChange::ManagerExited { at } => self.run_ending = RunEnding::ManagerExited { at },
            BootChange::BootFinished => self.run_ending = RunEnding::BootFinished,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        boot_model::{BootProgress, Phase},
        boot_test_fixtures::{MS, facts, test_vocabulary, waiting_rows},
    };

    #[test]
    fn applied_changes_match_the_direct_calls() {
        let mut applied = BootState::new(Phase::Host, &test_vocabulary());
        [
            BootChange::SetOrigin(100 * MS),
            BootChange::TrackUnit {
                facts: facts("web.service", &[]),
                activity: Activity::default(),
            },
            BootChange::SetRoot("web.service".to_owned()),
            BootChange::QueueJob {
                id: 1,
                unit: "web.service".to_owned(),
                kind: JobKind::BringsUp,
                at: 200 * MS,
            },
            BootChange::FinishJob {
                id: 1,
                result: JobResult::Done,
                at: 900 * MS,
            },
        ]
        .into_iter()
        .for_each(|change| applied.apply(change));
        let mut called = BootState::new(Phase::Host, &test_vocabulary());
        called.origin = 100 * MS;
        called.track_unit(facts("web.service", &[]), Activity::default());
        called.set_root("web.service".to_owned());
        called.queue_job(1, "web.service", JobKind::BringsUp, 200 * MS);
        called.finish_job(1, JobResult::Done, 900 * MS);
        assert_eq!(applied.tally(), called.tally());
        assert_eq!(applied.progress(), called.progress());
        assert_eq!(waiting_rows(&applied), waiting_rows(&called));
    }

    #[test]
    fn boot_finished_change_marks_the_boot_complete() {
        let mut state = BootState::new(Phase::Host, &test_vocabulary());
        assert_eq!(state.progress(), BootProgress::InProgress);
        state.apply(BootChange::BootFinished);
        assert_eq!(state.progress(), BootProgress::Finished);
    }
}
