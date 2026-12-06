use std::{iter::once, rc::Rc, time::Duration};

use ratatui_core::{
    buffer::Buffer,
    layout::{
        Constraint::{self, Fill, Length},
        Layout, Rect,
    },
    style::{Color, Style, Stylize},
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
    boot_model::{FailureKind, RowStatus, RunDeadline, TreeRow, UnitDescription, UnitKind},
    screen_settings::{
        color_scheme::TreeColors,
        font_glyphs::{Glyphs, TreeConnectors, UnitMarkers},
    },
};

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
    pub rows: &'a [TreeRow],
    pub hidden: usize,
    pub now: Duration,
    pub hide_runs_shorter_than: Duration,
    pub colors: &'a TreeColors<Color>,
    pub glyphs: &'a Glyphs,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowRole {
    StageHeading,
    Unit,
}

enum StageSearch {
    Searching,
    Found,
}

#[derive(PartialEq, Eq)]
enum PhasePlacement {
    InLabelColumn,
    OverTheTable,
}

enum SiblingPosition {
    Followed,
    Last,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Reached,
    Current,
    Upcoming,
    Inside,
}

fn row_role(row: &TreeRow) -> RowRole {
    match (row.depth, row.kind) {
        (0, UnitKind::Target) => RowRole::StageHeading,
        _ => RowRole::Unit,
    }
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
    pub(super) fn height_of(rows: usize, hidden: usize) -> u16 {
        u16::try_from((rows + usize::from(hidden > 0)).min(usize::from(u16::MAX)))
            .expect("the height is capped at u16::MAX")
            .saturating_add(TEXT_ROW_HEIGHT)
    }

    pub(super) fn height(&self) -> u16 {
        Self::height_of(self.rows.len(), self.hidden)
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

    fn run_timeout(&self, row: &TreeRow) -> RunTimeout {
        let RowStatus::Running {
            since,
            deadline: RunDeadline::At(deadline),
            ..
        } = row.status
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

    fn timeout_cell(&self, row: &TreeRow) -> Line<'static> {
        let limit_text = |limit| Line::from(WHOLE_UNITS.unsigned_duration_to_string(&limit));
        match self.run_timeout(row) {
            RunTimeout::Within(limit) => limit_text(limit).fg(self.colors.columns),
            RunTimeout::Exceeded(limit) => limit_text(limit).fg(self.colors.failed_unit),
            RunTimeout::NotShown => Line::default(),
        }
        .right_aligned()
    }

    fn stages(&self) -> impl Iterator<Item = Stage> {
        self.rows
            .iter()
            .scan(StageSearch::Searching, |search, row| {
                Some(match (row_role(row), row.status, &search) {
                    (RowRole::Unit, ..) => Stage::Inside,
                    (RowRole::StageHeading, RowStatus::Done, _) => Stage::Reached,
                    (RowRole::StageHeading, _, StageSearch::Searching) => {
                        *search = StageSearch::Found;
                        Stage::Current
                    }
                    (RowRole::StageHeading, _, StageSearch::Found) => Stage::Upcoming,
                })
            })
    }

    fn label_style(&self, row: &TreeRow, stage: Stage) -> Style {
        match stage {
            Stage::Current => Style::from(self.colors.current_stage).bold(),
            Stage::Reached => self.colors.reached_stage.into(),
            Stage::Upcoming | Stage::Inside => self.unit_label_style(row),
        }
    }

    fn unit_label_style(&self, row: &TreeRow) -> Style {
        match row.status {
            RowStatus::Failed(kind) if kind != FailureKind::DependencyFailed => {
                Style::from(self.colors.failed_unit).bold()
            }
            RowStatus::Failed(_) => Style::from(self.colors.failed_unit).dim(),
            _ if row.kind == UnitKind::Target => self.colors.target.into(),
            RowStatus::Running { .. } => self.colors.running_unit.into(),
            RowStatus::Waiting => self.colors.waiting_unit.into(),
            RowStatus::Done => self.colors.finished_unit.into(),
        }
    }

    fn status_marker(&self, row: &TreeRow, stage: Stage) -> Span<'static> {
        match stage {
            Stage::Current => {
                format!("{} ", self.glyphs.stage_current).fg(self.colors.current_stage)
            }
            Stage::Upcoming => format!("{} ", self.glyphs.stage_upcoming).fg(self.colors.target),
            Stage::Reached => format!("{} ", self.glyphs.done).fg(self.colors.reached_stage),
            Stage::Inside => self.unit_marker(row),
        }
    }

    fn unit_marker(&self, row: &TreeRow) -> Span<'static> {
        let framed = |mark: char| match self.glyphs.unit_markers {
            UnitMarkers::Bare { .. } => format!("{mark} "),
            UnitMarkers::Bracketed => format!("[{mark}] "),
        };
        match row.status {
            RowStatus::Failed(_) => framed(self.glyphs.failed).fg(self.colors.failed_unit),
            _ if row.kind == UnitKind::Target => Span::default(),
            RowStatus::Running { .. } => {
                framed(spinner_at(self.now, self.glyphs.spinner)).fg(self.colors.running_marker)
            }
            RowStatus::Waiting => match self.glyphs.unit_markers {
                UnitMarkers::Bare { waiting } => {
                    format!("{waiting} ").fg(self.colors.waiting_marker)
                }
                UnitMarkers::Bracketed => "[ ] ".fg(self.colors.waiting_marker),
            },
            RowStatus::Done => framed(self.glyphs.done).fg(self.colors.finished_marker),
        }
    }

    fn chained_label(&self, row: &TreeRow, room: usize) -> String {
        let link = format!(" {} ", self.glyphs.chain_link);
        let chained_labels: Vec<_> = once(row.label.as_str())
            .chain(row.chain.iter().map(String::as_str))
            .collect();
        let full = chained_labels.join(&link);
        let label = match row.chain.as_slice() {
            [_, .., last] if full.width() > room => {
                format!("{}{link}{}{link}{last}", row.label, self.glyphs.ellipsis)
            }
            _ => full,
        };
        fit_width(&label, room, self.glyphs.ellipsis)
    }

    fn columns(&self, width: u16) -> Columns {
        let timeout = if self
            .rows
            .iter()
            .any(|row| self.run_timeout(row) != RunTimeout::NotShown)
        {
            TimeoutColumn::Shown
        } else {
            TimeoutColumn::Hidden
        };
        let has_annotated_rows = self.rows.iter().any(|row| {
            row.chain.is_empty()
                && (row.description != UnitDescription::Missing || row.kind.tag().is_some())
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
    fn row(&self, row: &TreeRow, stage: Stage, prefix: String, columns: &Columns) -> Row<'static> {
        let marker = self.status_marker(row, stage);
        #[expect(
            clippy::disallowed_methods,
            reason = "when the prefix and marker fill the label column there is no room left for \
                      the label"
        )]
        let room = usize::from(columns.label).saturating_sub(prefix.width() + marker.width());
        let annotation = |text: &str, width: u16| {
            if row.chain.is_empty() {
                fit_width(text, usize::from(width), self.glyphs.ellipsis)
            } else {
                String::new()
            }
        };
        let timer = match row.status {
            RowStatus::Running { since, .. }
                if self.now.saturating_sub(since) >= self.hide_runs_shorter_than =>
            {
                RUNNING_ELAPSED.unsigned_duration_to_string(&self.now.saturating_sub(since))
            }
            _ => String::new(),
        };
        let style = self.label_style(row, stage);
        Row::new(
            columns.shown([
                Line::from(vec![
                    prefix.fg(self.colors.branches),
                    marker,
                    Span::styled(self.chained_label(row, room), style),
                ]),
                Line::from(annotation(
                    &row.kind.tag().map_or_else(String::new, |tag| {
                        format!("{}{tag}", self.glyphs.icons.kind_icon(row.kind))
                    }),
                    ANNOTATION_COLUMN_WIDTH,
                ))
                .fg(self.colors.columns),
                match (&row.description, columns.annotations) {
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
                self.timeout_cell(row),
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
        let shown = if usize::from(self.height() - TEXT_ROW_HEIGHT) > capacity {
            capacity.saturating_sub(1).min(self.rows.len())
        } else {
            self.rows.len()
        };
        let hidden = self.rows.len() - shown + self.hidden;
        let overflow = (hidden > 0).then(|| {
            Row::new([
                format!("{ENDED_TRUNK}{} {hidden} more", self.glyphs.ellipsis)
                    .fg(self.colors.overflow),
            ])
        });
        let columns = self.columns(area.width);
        let connectors = TreeConnectors::from(self.glyphs.tree);
        let table = Table::new(
            self.stages().take(shown).enumerate().map(|(index, stage)| {
                self.row(
                    &self.rows[index],
                    stage,
                    tree_prefix(self.rows, index, &connectors),
                    &columns,
                )
            }),
            columns.constraints.clone(),
        )
        .column_spacing(COLUMN_GAP_WIDTH)
        .header(self.header(&columns));
        match overflow {
            Some(overflow_row) => table.footer(overflow_row),
            None => table,
        }
        .render(area, buf);
        if self.phase_placement(&columns) == PhasePlacement::OverTheTable {
            let [phase_row, _] = area.layout(&Layout::vertical([Length(TEXT_ROW_HEIGHT), Fill(1)]));
            self.phase.render(phase_row, buf);
        }
    }
}

fn sibling_position(rows: &[TreeRow], index: usize, depth: usize) -> SiblingPosition {
    if rows[index + 1..]
        .iter()
        .take_while(|later_row| later_row.depth >= depth)
        .any(|later_row| later_row.depth == depth)
    {
        SiblingPosition::Followed
    } else {
        SiblingPosition::Last
    }
}

fn tree_prefix(rows: &[TreeRow], index: usize, connectors: &TreeConnectors) -> String {
    let depth = rows[index].depth;
    let trunks =
        (0..depth).map(
            |ancestor_depth| match sibling_position(rows, index, ancestor_depth) {
                SiblingPosition::Followed => connectors.passing_trunk.as_str(),
                SiblingPosition::Last => ENDED_TRUNK,
            },
        );
    let connector = match sibling_position(rows, index, depth) {
        SiblingPosition::Followed => connectors.branch.as_str(),
        SiblingPosition::Last => connectors.last_branch.as_str(),
    };
    once(ENDED_TRUNK)
        .chain(trunks)
        .chain(once(connector))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spinner_turns_once_per_step_whatever_the_frame_rate() {
        let plain_frames = Glyphs::default().spinner;
        let turned: String = (0..5)
            .map(|step| {
                spinner_at(
                    SPINNER_STEP * step + Duration::from_millis(16),
                    plain_frames,
                )
            })
            .collect();
        assert_eq!(turned, "|/-\\|");
        assert_eq!(
            spinner_at(Duration::from_millis(99), plain_frames),
            spinner_at(Duration::ZERO, plain_frames)
        );
    }

    fn at_depth(depth: usize) -> TreeRow {
        TreeRow {
            depth,
            label: String::new(),
            description: UnitDescription::Missing,
            kind: UnitKind::Service,
            status: RowStatus::Waiting,
            chain: Vec::new(),
        }
    }

    #[test]
    fn prefixes_close_each_branch_at_its_last_sibling() {
        let rows: Vec<TreeRow> = [0, 0, 1, 1, 2, 0].into_iter().map(at_depth).collect();
        let connectors = TreeConnectors::from(Glyphs::fitting(|_| false).tree);
        let prefixes: Vec<String> = (0..rows.len())
            .map(|index| tree_prefix(&rows, index, &connectors))
            .collect();
        assert_eq!(
            prefixes,
            [
                "   ├─ ",
                "   ├─ ",
                "   │  ├─ ",
                "   │  └─ ",
                "   │     └─ ",
                "   └─ ",
            ]
        );
    }
}
