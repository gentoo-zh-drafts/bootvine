use std::{iter::once, rc::Rc, time::Duration};

use ratatui_core::{
    buffer::Buffer,
    layout::{
        Constraint::{self, Fill, Length},
        Layout, Rect,
    },
    style::{Color, Style, Stylize},
    symbols::line,
    text::{Line, Span},
    widgets::Widget,
};
use ratatui_widgets::table::{Row, Table};
use unicode_width::UnicodeWidthStr;

use super::{
    ENDED_TRUNK, RUNNING_ELAPSED, WHOLE_UNITS, fit_width,
    screen_spacing::{ANNOTATION_COLUMN_WIDTH, COLUMN_GAP_WIDTH, TEXT_ROW_HEIGHT},
};
use crate::{
    boot_model::{
        BootTreeNode, FailureKind, RunDeadline, StageProgress, UnitDescription, UnitKind,
        UnitStatus, UnitSummary,
    },
    screen_glyphs::{Glyphs, UnitMarkers},
    screen_settings::color_scheme::TreeColors,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TreeConnectors {
    pub(super) branch: String,
    pub(super) last_branch: String,
    pub(super) passing_trunk: String,
}

impl From<&line::Set<'_>> for TreeConnectors {
    fn from(line_set: &line::Set<'_>) -> Self {
        Self {
            branch: format!("{}{} ", line_set.vertical_right, line_set.horizontal),
            last_branch: format!("{}{} ", line_set.bottom_left, line_set.horizontal),
            passing_trunk: format!("{}  ", line_set.vertical),
        }
    }
}

const SPINNER_STEP: Duration = Duration::from_millis(100);
const LABEL_SHARE: u16 = 3;
const DESCRIPTION_SHARE: u16 = 2;
const SHOW_TIMEOUT_AFTER: Duration = Duration::from_secs(5);
const TIMEOUT_HEADER: &str = "Timeout";

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunTimeout {
    Within(Duration),
    Exceeded(Duration),
    NotShown,
}

pub(super) struct UnitTree<'a> {
    pub phase: Line<'static>,
    pub tree_nodes: &'a [BootTreeNode],
    pub hidden: usize,
    pub now: Duration,
    pub hide_runs_shorter_than: Duration,
    pub colors: &'a TreeColors<Color>,
    pub glyphs: &'a Glyphs,
}

struct TreeLayout {
    columns: Columns,
    connectors: TreeConnectors,
}

struct Columns {
    constraints: Vec<Constraint>,
    label: u16,
    annotations: AnnotationColumns,
    timeout: TimeoutColumn,
}

#[derive(Clone, Copy)]
enum AnnotationColumns {
    Shown { description_width: u16 },
    Hidden,
}

#[derive(Clone, Copy)]
enum TimeoutColumn {
    Shown,
    Hidden,
}

#[derive(PartialEq, Eq)]
enum PhasePlacement {
    InLabelColumn,
    OverTheTable,
}

fn spinner_at(now: Duration, frames: &[char]) -> char {
    let steps = now.as_millis() / SPINNER_STEP.as_millis();
    let frame_count = u128::try_from(frames.len()).expect("a frame count fits in u128");
    frames[usize::try_from(steps % frame_count).expect("a frame index fits in usize")]
}

fn label_only_columns(width: u16, timeout: TimeoutColumn) -> Columns {
    let constraints = with_trailing_columns(vec![Fill(1)], timeout);
    let solved = solved_widths(&constraints, width);
    Columns {
        label: solved[0].width,
        constraints,
        annotations: AnnotationColumns::Hidden,
        timeout,
    }
}

fn annotated_columns(width: u16, timeout: TimeoutColumn) -> Columns {
    let constraints = with_trailing_columns(
        vec![
            Fill(LABEL_SHARE),
            Length(ANNOTATION_COLUMN_WIDTH),
            Fill(DESCRIPTION_SHARE),
        ],
        timeout,
    );
    let solved = solved_widths(&constraints, width);
    Columns {
        label: solved[0].width,
        annotations: AnnotationColumns::Shown {
            description_width: solved[2].width,
        },
        constraints,
        timeout,
    }
}

fn with_trailing_columns(leading: Vec<Constraint>, timeout: TimeoutColumn) -> Vec<Constraint> {
    let timeout_constraint = match timeout {
        TimeoutColumn::Shown => vec![Length(ANNOTATION_COLUMN_WIDTH)],
        TimeoutColumn::Hidden => Vec::new(),
    };
    leading
        .into_iter()
        .chain(once(Length(ANNOTATION_COLUMN_WIDTH)))
        .chain(timeout_constraint)
        .collect()
}

fn solved_widths(constraints: &[Constraint], width: u16) -> Rc<[Rect]> {
    Layout::horizontal(constraints)
        .spacing(COLUMN_GAP_WIDTH)
        .split(Rect::new(0, 0, width, TEXT_ROW_HEIGHT))
}

impl UnitTree<'_> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a tree taller than the terminal is cut by layout anyway, so the height caps at \
                  u16::MAX"
    )]
    pub(super) fn table_height(rows: usize, hidden: usize) -> u16 {
        u16::try_from((rows + usize::from(hidden > 0)).min(usize::from(u16::MAX)))
            .expect("the height is capped at u16::MAX")
            .saturating_add(TEXT_ROW_HEIGHT)
    }

    pub(super) fn height(&self) -> u16 {
        Self::table_height(
            BootTreeNode::depth_first(self.tree_nodes).count(),
            self.hidden,
        )
    }

    fn phase_placement(&self, columns: &Columns) -> PhasePlacement {
        if self.phase.width() <= usize::from(columns.label) {
            PhasePlacement::InLabelColumn
        } else {
            PhasePlacement::OverTheTable
        }
    }

    fn header(&self, columns: &Columns) -> Row<'static> {
        if self.phase_placement(columns) == PhasePlacement::OverTheTable {
            return Row::default().height(TEXT_ROW_HEIGHT);
        }
        let name = |text: &'static str| Line::from(text).fg(self.colors.columns);
        Row::new(columns.shown([
            self.phase.clone(),
            name("Kind"),
            name("Description"),
            name("Running").right_aligned(),
            name(TIMEOUT_HEADER).right_aligned(),
        ]))
    }

    fn run_timeout(&self, node: &BootTreeNode) -> RunTimeout {
        let BootTreeNode::Unit {
            unit_status:
                UnitStatus::Running {
                    since,
                    deadline: RunDeadline::At(deadline),
                    ..
                },
            ..
        } = *node
        else {
            return RunTimeout::NotShown;
        };
        #[expect(
            clippy::disallowed_methods,
            reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                      arrive out of order; showing zero keeps the boot screen up where a panic \
                      would blank the console"
        )]
        let elapsed = self.now.saturating_sub(since);
        #[expect(
            clippy::disallowed_methods,
            reason = "a deadline at or before the start leaves no time limit to show"
        )]
        let limit = deadline.saturating_sub(since);
        if elapsed < SHOW_TIMEOUT_AFTER {
            RunTimeout::NotShown
        } else if elapsed < limit {
            RunTimeout::Within(limit)
        } else {
            RunTimeout::Exceeded(limit)
        }
    }

    fn timeout_cell(&self, node: &BootTreeNode) -> Line<'static> {
        let limit_text = |limit| Line::from(WHOLE_UNITS.unsigned_duration_to_string(&limit));
        match self.run_timeout(node) {
            RunTimeout::Within(limit) => limit_text(limit).fg(self.colors.columns),
            RunTimeout::Exceeded(limit) => limit_text(limit).fg(self.colors.failed_unit),
            RunTimeout::NotShown => Line::default(),
        }
        .right_aligned()
    }

    fn table_rows(
        &self,
        tree_nodes: &[BootTreeNode],
        trunk_prefix: &str,
        layout: &TreeLayout,
    ) -> Vec<Row<'static>> {
        tree_nodes
            .iter()
            .enumerate()
            .flat_map(|(index, node)| {
                let (connector, passing_trunk) = if index + 1 == tree_nodes.len() {
                    (layout.connectors.last_branch.as_str(), ENDED_TRUNK)
                } else {
                    (
                        layout.connectors.branch.as_str(),
                        layout.connectors.passing_trunk.as_str(),
                    )
                };
                once(self.table_row(node, format!("{trunk_prefix}{connector}"), &layout.columns))
                    .chain(self.table_rows(
                        node.child_nodes(),
                        &format!("{trunk_prefix}{passing_trunk}"),
                        layout,
                    ))
            })
            .collect()
    }

    fn label_style(&self, node: &BootTreeNode) -> Style {
        match node {
            BootTreeNode::Stage {
                stage_progress: StageProgress::Current,
                ..
            } => Style::from(self.colors.current_stage).bold(),
            BootTreeNode::Stage {
                stage_progress: StageProgress::Reached,
                ..
            } => self.colors.reached_stage.into(),
            BootTreeNode::Stage {
                stage_progress: StageProgress::Upcoming,
                ..
            } => self.colors.target.into(),
            BootTreeNode::Unit {
                unit, unit_status, ..
            } => self.unit_label_style(unit, *unit_status),
        }
    }

    fn unit_label_style(&self, unit: &UnitSummary, unit_status: UnitStatus) -> Style {
        match unit_status {
            UnitStatus::Failed(kind) if kind != FailureKind::DependencyFailed => {
                Style::from(self.colors.failed_unit).bold()
            }
            UnitStatus::Failed(_) => Style::from(self.colors.failed_unit).dim(),
            _ if unit.unit_kind == UnitKind::Target => self.colors.target.into(),
            UnitStatus::Running { .. } => self.colors.running_unit.into(),
            UnitStatus::Waiting => self.colors.waiting_unit.into(),
            UnitStatus::Done => self.colors.finished_unit.into(),
        }
    }

    fn status_marker(&self, node: &BootTreeNode) -> Span<'static> {
        match node {
            BootTreeNode::Stage {
                stage_progress: StageProgress::Current,
                ..
            } => format!("{} ", self.glyphs.stage_current).fg(self.colors.current_stage),
            BootTreeNode::Stage {
                stage_progress: StageProgress::Upcoming,
                ..
            } => format!("{} ", self.glyphs.stage_upcoming).fg(self.colors.target),
            BootTreeNode::Stage {
                stage_progress: StageProgress::Reached,
                ..
            } => format!("{} ", self.glyphs.done).fg(self.colors.reached_stage),
            BootTreeNode::Unit {
                unit, unit_status, ..
            } => self.unit_marker(unit, *unit_status),
        }
    }

    fn unit_marker(&self, unit: &UnitSummary, unit_status: UnitStatus) -> Span<'static> {
        let framed = |mark: char| match self.glyphs.unit_markers {
            UnitMarkers::Bare { .. } => format!("{mark} "),
            UnitMarkers::Bracketed => format!("[{mark}] "),
        };
        match unit_status {
            UnitStatus::Failed(_) => framed(self.glyphs.failed).fg(self.colors.failed_unit),
            _ if unit.unit_kind == UnitKind::Target => Span::default(),
            UnitStatus::Running { .. } => {
                framed(spinner_at(self.now, self.glyphs.spinner)).fg(self.colors.running_marker)
            }
            UnitStatus::Waiting => match self.glyphs.unit_markers {
                UnitMarkers::Bare { waiting } => {
                    format!("{waiting} ").fg(self.colors.waiting_marker)
                }
                UnitMarkers::Bracketed => "[ ] ".fg(self.colors.waiting_marker),
            },
            UnitStatus::Done => framed(self.glyphs.done).fg(self.colors.finished_marker),
        }
    }

    fn chained_label(&self, label: &str, folded_chain: &[String], room: usize) -> String {
        let link = format!(" {} ", self.glyphs.chain_link);
        let chained_labels: Vec<_> = once(label)
            .chain(folded_chain.iter().map(String::as_str))
            .collect();
        let full = chained_labels.join(&link);
        let label = match folded_chain {
            [_, .., last] if full.width() > room => {
                format!("{label}{link}{}{link}{last}", self.glyphs.ellipsis)
            }
            _ => full,
        };
        fit_width(&label, room, self.glyphs.ellipsis)
    }

    fn columns(&self, width: u16) -> Columns {
        let timeout = if BootTreeNode::depth_first(self.tree_nodes)
            .any(|node| self.run_timeout(node) != RunTimeout::NotShown)
        {
            TimeoutColumn::Shown
        } else {
            TimeoutColumn::Hidden
        };
        let has_annotated_rows = BootTreeNode::depth_first(self.tree_nodes).any(|node| {
            node.folded_chain().is_empty()
                && (node.summary().unit_description != UnitDescription::Missing
                    || node.summary().unit_kind.tag().is_some())
        });
        let annotated = annotated_columns(width, timeout);
        match annotated.annotations {
            AnnotationColumns::Shown { description_width }
                if has_annotated_rows && description_width >= ANNOTATION_COLUMN_WIDTH =>
            {
                annotated
            }
            AnnotationColumns::Shown { .. } | AnnotationColumns::Hidden => {
                label_only_columns(width, timeout)
            }
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                  arrive out of order; showing zero keeps the boot screen up where a panic would \
                  blank the console"
    )]
    fn table_row(
        &self,
        node: &BootTreeNode,
        branch_prefix: String,
        columns: &Columns,
    ) -> Row<'static> {
        let summary = node.summary();
        let folded_chain = node.folded_chain();
        let marker = self.status_marker(node);
        #[expect(
            clippy::disallowed_methods,
            reason = "when the prefix and marker fill the label column there is no room left for \
                      the label"
        )]
        let room =
            usize::from(columns.label).saturating_sub(branch_prefix.width() + marker.width());
        let annotation = |text: &str, width: u16| {
            if folded_chain.is_empty() {
                fit_width(text, usize::from(width), self.glyphs.ellipsis)
            } else {
                String::new()
            }
        };
        let timer = match node {
            BootTreeNode::Unit {
                unit_status: UnitStatus::Running { since, .. },
                ..
            } if self.now.saturating_sub(*since) >= self.hide_runs_shorter_than => {
                RUNNING_ELAPSED.unsigned_duration_to_string(&self.now.saturating_sub(*since))
            }
            _ => String::new(),
        };
        let style = self.label_style(node);
        Row::new(
            columns.shown([
                Line::from(vec![
                    branch_prefix.fg(self.colors.branches),
                    marker,
                    Span::styled(
                        self.chained_label(&summary.display_label, folded_chain, room),
                        style,
                    ),
                ]),
                Line::from(annotation(
                    &summary.unit_kind.tag().map_or_else(String::new, |tag| {
                        format!("{}{tag}", self.glyphs.icons.kind_icon(summary.unit_kind))
                    }),
                    ANNOTATION_COLUMN_WIDTH,
                ))
                .fg(self.colors.columns),
                match (&summary.unit_description, columns.annotations) {
                    (
                        UnitDescription::Text(description),
                        AnnotationColumns::Shown { description_width },
                    ) => Line::from(annotation(description, description_width))
                        .fg(self.colors.columns),
                    (UnitDescription::Missing, _) | (_, AnnotationColumns::Hidden) => {
                        Line::default()
                    }
                },
                Line::from(timer).style(style).right_aligned(),
                self.timeout_cell(node),
            ]),
        )
    }
}

impl Columns {
    fn shown<Cell>(&self, cells: [Cell; 5]) -> impl Iterator<Item = Cell> {
        let [label, kind, description, running, timeout] = cells;
        let annotations = match self.annotations {
            AnnotationColumns::Shown { .. } => vec![kind, description],
            AnnotationColumns::Hidden => Vec::new(),
        };
        let timeouts = match self.timeout {
            TimeoutColumn::Shown => vec![timeout],
            TimeoutColumn::Hidden => Vec::new(),
        };
        once(label)
            .chain(annotations)
            .chain(once(running))
            .chain(timeouts)
    }
}

impl Widget for UnitTree<'_> {
    #[expect(
        clippy::disallowed_methods,
        reason = "an area shorter than the header, or than one row plus the overflow note, shows \
                  no unit rows"
    )]
    fn render(self, area: Rect, buf: &mut Buffer) {
        let capacity = usize::from(area.height.saturating_sub(TEXT_ROW_HEIGHT));
        let node_count = BootTreeNode::depth_first(self.tree_nodes).count();
        let shown = if usize::from(self.height() - TEXT_ROW_HEIGHT) > capacity {
            capacity.saturating_sub(1).min(node_count)
        } else {
            node_count
        };
        let hidden = node_count - shown + self.hidden;
        let overflow = (hidden > 0).then(|| {
            Row::new([
                format!("{ENDED_TRUNK}{} {hidden} more", self.glyphs.ellipsis)
                    .fg(self.colors.overflow),
            ])
        });
        let layout = TreeLayout {
            columns: self.columns(area.width),
            connectors: TreeConnectors::from(self.glyphs.tree),
        };
        let table = Table::new(
            self.table_rows(self.tree_nodes, ENDED_TRUNK, &layout)
                .into_iter()
                .take(shown),
            layout.columns.constraints.clone(),
        )
        .column_spacing(COLUMN_GAP_WIDTH)
        .header(self.header(&layout.columns));
        match overflow {
            Some(overflow_row) => table.footer(overflow_row),
            None => table,
        }
        .render(area, buf);
        if self.phase_placement(&layout.columns) == PhasePlacement::OverTheTable {
            let [phase_row, _] = area.layout(&Layout::vertical([Length(TEXT_ROW_HEIGHT), Fill(1)]));
            self.phase.render(phase_row, buf);
        }
    }
}
