use std::iter::successors;

use crate::boot_model::{BootTreeNode, UnitKind, UnitStatus};

const MIN_FOLDED_LINKS: usize = 2;

pub(super) fn nodes_within_height(forest: &[BootTreeNode], budget: usize) -> Vec<BootTreeNode> {
    [forest.to_vec(), fold_forest(forest.to_vec())]
        .into_iter()
        .find(|fitted| BootTreeNode::depth_first(fitted).count() <= budget)
        .unwrap_or_else(|| {
            let essential =
                BootTreeNode::depth_first(&prune_to_running(forest.to_vec(), 0)).count();
            #[expect(
                clippy::disallowed_methods,
                reason = "when the running units alone exceed the budget there is no spare room \
                          for folded rows"
            )]
            let spare = budget.saturating_sub(essential + 1);
            fold_forest(prune_to_running(forest.to_vec(), spare))
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TreeAnchor {
    Anchored,
    Prunable,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunningPath {
    LeadsThere,
    LeadsNowhere,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChainRole {
    Link,
    End,
}

#[derive(Clone, Copy)]
enum ChainFolding {
    Root,
    Nested,
}

fn fold_forest(forest: Vec<BootTreeNode>) -> Vec<BootTreeNode> {
    forest
        .into_iter()
        .map(|root| root.fold(ChainFolding::Root))
        .collect()
}

fn prune_to_running(forest: Vec<BootTreeNode>, mut spare: usize) -> Vec<BootTreeNode> {
    forest
        .into_iter()
        .filter_map(|root| {
            let anchor = match &root {
                BootTreeNode::Stage { .. } => TreeAnchor::Anchored,
                BootTreeNode::Unit { unit, .. } if unit.unit_kind == UnitKind::Target => {
                    TreeAnchor::Anchored
                }
                BootTreeNode::Unit { .. } => TreeAnchor::Prunable,
            };
            root.keep_on_paths_to_running(anchor, &mut spare)
        })
        .collect()
}

impl BootTreeNode {
    fn running_path(&self) -> RunningPath {
        match self {
            Self::Unit {
                unit_status: UnitStatus::Running { .. } | UnitStatus::Failed(_),
                ..
            } => RunningPath::LeadsThere,
            Self::Stage { child_nodes, .. } | Self::Unit { child_nodes, .. } => child_nodes
                .iter()
                .map(Self::running_path)
                .find(|path| *path == RunningPath::LeadsThere)
                .unwrap_or(RunningPath::LeadsNowhere),
        }
    }

    fn keep_on_paths_to_running(self, anchor: TreeAnchor, spare: &mut usize) -> Option<Self> {
        if anchor == TreeAnchor::Prunable && self.running_path() == RunningPath::LeadsNowhere {
            *spare = spare.checked_sub(1)?;
        }
        let kept_children = |child_nodes: Vec<Self>, spare: &mut usize| -> Vec<Self> {
            child_nodes
                .into_iter()
                .filter_map(|child| child.keep_on_paths_to_running(TreeAnchor::Prunable, spare))
                .collect()
        };
        Some(match self {
            Self::Stage {
                target,
                stage_progress,
                child_nodes,
            } => Self::Stage {
                target,
                stage_progress,
                child_nodes: kept_children(child_nodes, spare),
            },
            Self::Unit {
                unit,
                unit_status,
                folded_chain,
                child_nodes,
            } => Self::Unit {
                unit,
                unit_status,
                folded_chain,
                child_nodes: kept_children(child_nodes, spare),
            },
        })
    }

    fn chain_role(&self) -> ChainRole {
        match self {
            Self::Unit {
                unit_status: UnitStatus::Waiting,
                child_nodes,
                ..
            } if child_nodes.len() == 1 => ChainRole::Link,
            Self::Stage { .. } | Self::Unit { .. } => ChainRole::End,
        }
    }

    fn foldable_links(&self) -> usize {
        successors(Some(self), |cursor| {
            (cursor.chain_role() == ChainRole::Link
                && cursor.child_nodes()[0].chain_role() == ChainRole::Link)
                .then(|| &cursor.child_nodes()[0])
        })
        .count()
        .checked_sub(1)
        .expect("successors yields at least the starting node")
    }

    fn fold(self, folding: ChainFolding) -> Self {
        let links = match folding {
            ChainFolding::Nested => self.foldable_links(),
            ChainFolding::Root => 0,
        };
        match self {
            Self::Stage {
                target,
                stage_progress,
                child_nodes,
            } => Self::Stage {
                target,
                stage_progress,
                child_nodes: fold_nested(child_nodes),
            },
            Self::Unit {
                unit,
                unit_status,
                mut folded_chain,
                mut child_nodes,
            } => {
                if links >= MIN_FOLDED_LINKS {
                    (0..links).for_each(|_| {
                        let Self::Unit {
                            unit: linked_unit,
                            child_nodes: linked_children,
                            ..
                        } = child_nodes.remove(0)
                        else {
                            unreachable!("only units are links of a chain");
                        };
                        folded_chain.push(linked_unit.display_label);
                        child_nodes = linked_children;
                    });
                }
                Self::Unit {
                    unit,
                    unit_status,
                    folded_chain,
                    child_nodes: fold_nested(child_nodes),
                }
            }
        }
    }
}

fn fold_nested(child_nodes: Vec<BootTreeNode>) -> Vec<BootTreeNode> {
    child_nodes
        .into_iter()
        .map(|child| child.fold(ChainFolding::Nested))
        .collect()
}
