use std::time::Duration;

use super::{ActiveState, BootState, Outcome, Progress, TransitionTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MilestoneRow {
    pub label: String,
    pub finished_units: usize,
    pub started_at: Duration,
    pub reached_at: Duration,
}

struct MilestoneCursor {
    previous: Duration,
    consumed: usize,
}

impl BootState {
    fn milestone_reached_at(&self, target: &str) -> Option<Duration> {
        let record = self.units.get(target)?;
        match record.progress {
            Progress::Finished(Outcome::Succeeded { at }) => Some(at),
            Progress::Untouched => match (record.activity.state, record.activity.active_enter) {
                (ActiveState::Active, TransitionTime::At(entered_at))
                    if entered_at >= self.origin =>
                {
                    Some(entered_at)
                }
                _ => None,
            },
            Progress::Pending(_) | Progress::Finished(Outcome::Failed(_) | Outcome::Abandoned) => {
                None
            }
        }
    }

    #[must_use]
    pub fn milestones(&self) -> Vec<MilestoneRow> {
        let mut succeeded: Vec<Duration> = self
            .units
            .values()
            .filter_map(|record| match record.progress {
                Progress::Finished(Outcome::Succeeded { at }) => Some(at),
                _ => None,
            })
            .collect();
        succeeded.sort_unstable();
        let start = MilestoneCursor {
            previous: self
                .finished_stages
                .last()
                .map_or(self.origin, |stage| stage.reached_at),
            consumed: 0,
        };
        let reached_rows = self
            .milestone_targets
            .iter()
            .scan(start, |cursor, target| {
                Some(self.milestone_reached_at(target).map(|reached_at| {
                    let upto = succeeded.partition_point(|at| *at <= reached_at);
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "a milestone listed after one it was reached before has no units \
                                  of its own left, so it counts zero"
                    )]
                    let row = MilestoneRow {
                        label: target.clone(),
                        finished_units: upto.saturating_sub(cursor.consumed),
                        started_at: cursor.previous.min(reached_at),
                        reached_at,
                    };
                    cursor.consumed = cursor.consumed.max(upto);
                    cursor.previous = reached_at;
                    row
                }))
            })
            .flatten();
        self.finished_stages
            .iter()
            .map(|stage| MilestoneRow {
                label: stage.label.to_owned(),
                finished_units: stage.finished_units,
                started_at: stage.started_at,
                reached_at: stage.reached_at,
            })
            .chain(reached_rows)
            .collect()
    }
}
