use std::{collections::HashSet, iter::from_fn, time::Duration};

use petgraph::{
    Direction::Incoming,
    graphmap::DiGraphMap,
    visit::{Dfs, Walker},
};

use super::{
    BootJobs, FailureKind, JobKind, Outcome, PendingJob, PendingRun, Phase, Progress, RunDeadline,
    TransitionTime, UnitDescription, UnitFacts, UnitKind, UnitRecord,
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
pub enum UnitStatus {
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
pub struct UnitSummary {
    pub display_label: String,
    pub unit_description: UnitDescription,
    pub unit_kind: UnitKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageProgress {
    Reached,
    Current,
    Upcoming,
}

#[derive(Clone, Debug)]
pub enum BootTreeNode {
    Stage {
        target: UnitSummary,
        stage_progress: StageProgress,
        child_nodes: Vec<BootTreeNode>,
    },
    Unit {
        unit: UnitSummary,
        unit_status: UnitStatus,
        folded_chain: Vec<String>,
        child_nodes: Vec<BootTreeNode>,
    },
}

impl From<&UnitFacts> for UnitSummary {
    fn from(facts: &UnitFacts) -> Self {
        Self {
            display_label: display_label(facts),
            unit_description: summary(facts),
            unit_kind: facts.kind,
        }
    }
}

impl BootTreeNode {
    fn into_stage(self, stage_search: &mut StageSearch) -> Option<Self> {
        let Self::Unit {
            unit,
            unit_status,
            folded_chain,
            child_nodes,
        } = self
        else {
            return Some(self);
        };
        if unit_status == UnitStatus::Done && child_nodes.is_empty() {
            return None;
        }
        if unit.unit_kind != UnitKind::Target {
            return Some(Self::Unit {
                unit,
                unit_status,
                folded_chain,
                child_nodes,
            });
        }
        let stage_progress = match (unit_status, &stage_search) {
            (UnitStatus::Done, _) => StageProgress::Reached,
            (_, StageSearch::Searching) => {
                *stage_search = StageSearch::Found;
                StageProgress::Current
            }
            (_, StageSearch::Found) => StageProgress::Upcoming,
        };
        Some(Self::Stage {
            target: unit,
            stage_progress,
            child_nodes,
        })
    }

    #[must_use]
    pub fn summary(&self) -> &UnitSummary {
        match self {
            Self::Stage { target, .. } => target,
            Self::Unit { unit, .. } => unit,
        }
    }

    #[must_use]
    pub fn folded_chain(&self) -> &[String] {
        match self {
            Self::Stage { .. } => &[],
            Self::Unit { folded_chain, .. } => folded_chain,
        }
    }

    #[must_use]
    pub fn child_nodes(&self) -> &[Self] {
        match self {
            Self::Stage { child_nodes, .. } | Self::Unit { child_nodes, .. } => child_nodes,
        }
    }

    pub fn depth_first(forest: &[Self]) -> impl Iterator<Item = &Self> {
        let mut pending: Vec<&Self> = forest.iter().rev().collect();
        from_fn(move || {
            let node = pending.pop()?;
            pending.extend(node.child_nodes().iter().rev());
            Some(node)
        })
    }
}

enum StageSearch {
    Searching,
    Found,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SiblingRank {
    RunningSince(Duration),
    Failed,
    Waiting,
}

impl UnitRecord {
    fn unit_status(&self) -> UnitStatus {
        match self.progress {
            Progress::Pending(job) => match self.pending_run(job) {
                PendingRun::RunningSince(since) => UnitStatus::Running {
                    queued_at: job.queued_at,
                    since,
                    deadline: self.run_deadline(job, since),
                },
                PendingRun::Waiting => UnitStatus::Waiting,
                PendingRun::FailedWhileQueued => UnitStatus::Failed(FailureKind::Broke),
            },
            Progress::Finished(Outcome::Failed(kind)) => UnitStatus::Failed(kind),
            Progress::Finished(_) | Progress::Untouched => UnitStatus::Done,
        }
    }
}

impl BootJobs {
    #[must_use]
    pub fn waiting_forest(&self, finished_since: Duration) -> Vec<BootTreeNode> {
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
        let mut stage_search = StageSearch::Searching;
        let stage_nodes: Vec<BootTreeNode> = stages
            .iter()
            .filter_map(|stage| {
                if visited.contains(stage) {
                    return None;
                }
                let grown = self.grow(stage, &graph, &mut visited);
                grown.into_stage(&mut stage_search)
            })
            .collect();
        let unit_nodes: Vec<BootTreeNode> = unblocked
            .into_iter()
            .chain(leftovers)
            .filter_map(|top| {
                if visited.contains(top) {
                    return None;
                }
                let node = self.grow(top, &graph, &mut visited);
                match &node {
                    BootTreeNode::Unit {
                        unit_status: UnitStatus::Done,
                        child_nodes,
                        ..
                    } if child_nodes.is_empty() => None,
                    BootTreeNode::Unit { .. } | BootTreeNode::Stage { .. } => Some(node),
                }
            })
            .collect();
        stage_nodes.into_iter().chain(unit_nodes).collect()
    }

    fn grow<'a>(
        &'a self,
        unit: &'a str,
        graph: &WaitingGraph<'a>,
        visited: &mut HashSet<&'a str>,
    ) -> BootTreeNode {
        visited.insert(unit);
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
        let child_nodes = children
            .into_iter()
            .map(|child| {
                visited.remove(child);
                self.grow(child, graph, visited)
            })
            .collect();
        BootTreeNode::Unit {
            unit: UnitSummary::from(&self.units[unit].facts),
            unit_status: self.units[unit].unit_status(),
            folded_chain: Vec::new(),
            child_nodes,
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
                    PendingRun::FailedWhileQueued => SiblingRank::Failed,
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
