use std::{collections::HashSet, time::Duration};

use petgraph::{
    Direction::Incoming,
    graphmap::DiGraphMap,
    visit::{Dfs, Walker},
};

use super::{
    BootState, FailureKind, JobKind, Outcome, PendingJob, PendingRun, Phase, Progress, RunDeadline,
    TransitionTime, UnitDescription, UnitKind, UnitRecord,
    unit_facts::{display_label, summary},
};

type WaitingGraph<'a> = DiGraphMap<&'a str, ()>;

struct WaitingEdge<'a> {
    waiter: &'a str,
    dependency: &'a str,
}

struct ReachableSibling<'a> {
    unit: &'a str,
    reaches: HashSet<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowStatus {
    Waiting,
    Running {
        queued_at: Duration,
        since: Duration,
        deadline: RunDeadline,
    },
    Failed(FailureKind),
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub depth: usize,
    pub label: String,
    pub description: UnitDescription,
    pub kind: UnitKind,
    pub status: RowStatus,
    pub chain: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct TreeNode {
    pub row: TreeRow,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    fn flatten_into(self, depth: usize, rows: &mut Vec<TreeRow>) {
        rows.push(TreeRow { depth, ..self.row });
        self.children
            .into_iter()
            .for_each(|child| child.flatten_into(depth + 1, rows));
    }
}

#[must_use]
pub fn flatten_forest(forest: Vec<TreeNode>) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    forest
        .into_iter()
        .for_each(|root| root.flatten_into(0, &mut rows));
    rows
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SiblingRank {
    RunningSince(Duration),
    Failed,
    Waiting,
}

impl UnitRecord {
    fn row_status(&self) -> RowStatus {
        match self.progress {
            Progress::Pending(job) => match self.pending_run(job) {
                PendingRun::RunningSince(since) => RowStatus::Running {
                    queued_at: job.queued_at,
                    since,
                    deadline: self.run_deadline(job, since),
                },
                PendingRun::Waiting => RowStatus::Waiting,
            },
            Progress::Finished(Outcome::Failed(kind)) => RowStatus::Failed(kind),
            Progress::Finished(_) | Progress::Untouched => RowStatus::Done,
        }
    }
}

impl BootState {
    #[must_use]
    pub fn waiting_forest(&self, finished_since: Duration) -> Vec<TreeNode> {
        let milestone = |unit: &str| self.milestone_targets.iter().any(|target| target == unit);
        let mut graph = WaitingGraph::new();
        self.units
            .iter()
            .filter(|(name, record)| match record.progress {
                Progress::Pending(_) | Progress::Finished(Outcome::Failed(_)) => true,
                Progress::Finished(Outcome::Succeeded { at }) => {
                    at >= finished_since || milestone(name)
                }
                Progress::Finished(Outcome::Abandoned) => milestone(name),
                Progress::Untouched => false,
            })
            .for_each(|(name, _)| {
                graph.add_node(name.as_str());
            });
        let edges: Vec<WaitingEdge> = graph
            .nodes()
            .flat_map(|waiter| {
                self.waits_for(waiter, &graph)
                    .into_iter()
                    .map(move |dependency| WaitingEdge { waiter, dependency })
            })
            .collect();
        edges.into_iter().for_each(|edge| {
            graph.add_edge(edge.waiter, edge.dependency, ());
        });
        let root = self.root.unit().filter(|root| graph.contains_node(root));
        let stages: Vec<&str> = self
            .milestone_targets
            .iter()
            .map(String::as_str)
            .filter(|target| graph.contains_node(target))
            .chain(root.filter(|root| !milestone(root)))
            .collect();
        let mut unblocked: Vec<&str> = graph
            .nodes()
            .filter(|name| {
                graph.neighbors_directed(name, Incoming).next().is_none() && !stages.contains(name)
            })
            .collect();
        self.sort_siblings(&mut unblocked);
        let mut leftovers: Vec<&str> = graph.nodes().collect();
        self.sort_siblings(&mut leftovers);
        if self.phase == Phase::User {
            unblocked.clear();
            leftovers.clear();
        }
        let mut visited = HashSet::new();
        let mut forest = Vec::new();
        stages
            .iter()
            .copied()
            .chain(unblocked)
            .chain(leftovers)
            .for_each(|top| {
                if visited.contains(top) {
                    return;
                }
                let stage = self.grow(top, &graph, &mut visited);
                if stage.row.status != RowStatus::Done || !stage.children.is_empty() {
                    forest.push(stage);
                }
            });
        forest
    }

    fn grow<'a>(
        &'a self,
        unit: &'a str,
        graph: &WaitingGraph<'a>,
        visited: &mut HashSet<&'a str>,
    ) -> TreeNode {
        visited.insert(unit);
        let record = &self.units[unit];
        let row = TreeRow {
            depth: 0,
            label: display_label(&record.facts),
            description: summary(&record.facts),
            kind: record.facts.kind,
            status: record.row_status(),
            chain: Vec::new(),
        };
        let siblings: Vec<ReachableSibling> = graph
            .neighbors(unit)
            .filter(|dependency| {
                !visited.contains(dependency)
                    && !self
                        .milestone_targets
                        .iter()
                        .any(|target| target == dependency)
            })
            .map(|sibling| ReachableSibling {
                unit: sibling,
                reaches: Dfs::new(graph, sibling).iter(graph).collect(),
            })
            .collect();
        let mut children: Vec<&str> = siblings
            .iter()
            .filter(|child| {
                !siblings.iter().any(|sibling| {
                    sibling.unit != child.unit
                        && sibling.reaches.contains(child.unit)
                        && !child.reaches.contains(sibling.unit)
                })
            })
            .map(|child| child.unit)
            .collect();
        self.sort_siblings(&mut children);
        visited.extend(children.iter().copied());
        TreeNode {
            row,
            children: children
                .into_iter()
                .map(|child| {
                    visited.remove(child);
                    self.grow(child, graph, visited)
                })
                .collect(),
        }
    }

    fn waits_for<'a>(&'a self, waiter: &str, graph: &WaitingGraph) -> Vec<&'a str> {
        let Some(record) = self.units.get(waiter) else {
            return Vec::new();
        };
        let takes_down = |waiting_record: &UnitRecord| {
            matches!(
                waiting_record.progress,
                Progress::Pending(PendingJob {
                    kind: JobKind::TakesDown,
                    ..
                })
            )
        };
        let pending_job = |dependency: &&'a str| graph.contains_node(dependency);
        let taking_down = |dependency: &&'a str| takes_down(&self.units[*dependency]);
        let after = record.facts.after.iter().map(String::as_str);
        let before = record.facts.before.iter().map(String::as_str);
        if takes_down(record) {
            before.filter(pending_job).filter(taking_down).collect()
        } else {
            after
                .filter(pending_job)
                .chain(before.filter(pending_job).filter(taking_down))
                .collect()
        }
    }

    fn sort_siblings(&self, names: &mut [&str]) {
        let rank = |name: &str| {
            let record = &self.units[name];
            match record.progress {
                Progress::Pending(job) => match record.pending_run(job) {
                    PendingRun::RunningSince(since) => SiblingRank::RunningSince(since),
                    PendingRun::Waiting => SiblingRank::Waiting,
                },
                Progress::Finished(Outcome::Succeeded { at }) => {
                    SiblingRank::RunningSince(match record.activity.inactive_exit {
                        TransitionTime::At(started_at) => started_at,
                        TransitionTime::Unreported => at,
                    })
                }
                Progress::Finished(Outcome::Failed(_)) => SiblingRank::Failed,
                Progress::Finished(Outcome::Abandoned) | Progress::Untouched => {
                    SiblingRank::Waiting
                }
            }
        };
        names.sort_by(|left, right| rank(left).cmp(&rank(right)).then_with(|| left.cmp(right)));
    }
}
