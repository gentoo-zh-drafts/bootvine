use std::iter::successors;

use crate::boot_model::{RowStatus, TreeNode, TreeRow, UnitKind, flatten_forest};

const MIN_FOLDED_LINKS: usize = 2;

pub(super) fn rows_within_height(forest: &[TreeNode], budget: usize) -> Vec<TreeRow> {
    [forest.to_vec(), fold_forest(forest.to_vec())]
        .into_iter()
        .map(flatten_forest)
        .find(|rows| rows.len() <= budget)
        .unwrap_or_else(|| {
            let essential = flatten_forest(prune_to_running(forest.to_vec(), 0)).len();
            #[expect(
                clippy::disallowed_methods,
                reason = "when the running units alone exceed the budget there is no spare room \
                          for folded rows"
            )]
            let spare = budget.saturating_sub(essential + 1);
            flatten_forest(fold_forest(prune_to_running(forest.to_vec(), spare)))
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

fn fold_forest(forest: Vec<TreeNode>) -> Vec<TreeNode> {
    forest
        .into_iter()
        .map(|root| root.fold(ChainFolding::Root))
        .collect()
}

fn prune_to_running(forest: Vec<TreeNode>, mut spare: usize) -> Vec<TreeNode> {
    forest
        .into_iter()
        .filter_map(|root| {
            let anchor = match root.row.kind {
                UnitKind::Target => TreeAnchor::Anchored,
                _ => TreeAnchor::Prunable,
            };
            root.keep_on_paths_to_running(anchor, &mut spare)
        })
        .collect()
}

impl TreeNode {
    fn running_path(&self) -> RunningPath {
        match self.row.status {
            RowStatus::Running { .. } | RowStatus::Failed(_) => RunningPath::LeadsThere,
            RowStatus::Waiting | RowStatus::Done => self
                .children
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
        Some(Self {
            children: self
                .children
                .into_iter()
                .filter_map(|child| child.keep_on_paths_to_running(TreeAnchor::Prunable, spare))
                .collect(),
            row: self.row,
        })
    }

    fn chain_role(&self) -> ChainRole {
        match (self.row.status, self.children.as_slice()) {
            (RowStatus::Waiting, [_]) => ChainRole::Link,
            _ => ChainRole::End,
        }
    }

    fn foldable_links(&self) -> usize {
        successors(Some(self), |cursor| {
            (cursor.chain_role() == ChainRole::Link
                && cursor.children[0].chain_role() == ChainRole::Link)
                .then(|| &cursor.children[0])
        })
        .count()
        .checked_sub(1)
        .expect("successors yields at least the starting node")
    }

    fn fold(mut self, folding: ChainFolding) -> Self {
        let links = match folding {
            ChainFolding::Nested => self.foldable_links(),
            ChainFolding::Root => 0,
        };
        if links >= MIN_FOLDED_LINKS {
            (0..links).for_each(|_| {
                let only_child = self.children.remove(0);
                self.row.chain.push(only_child.row.label);
                self.children = only_child.children;
            });
        }
        self.children = self
            .children
            .into_iter()
            .map(|child| child.fold(ChainFolding::Nested))
            .collect();
        self
    }
}
