pub mod console_palette;
mod failure_panel;
mod run_timeline;
mod screen_chrome;
mod screen_spacing;
mod shell_handover_summary;
mod stage_summary;
mod tree_height_fitting;
mod unit_tree;

use std::{iter::once, rc::Rc, time::Duration};

use jiff::fmt::friendly::{Designator, FractionalUnit, Spacing, SpanPrinter};
use ratatui_core::{
    buffer::Buffer,
    layout::{
        Constraint::{self, Fill, Length},
        Layout, Rect,
    },
    style::Color,
    symbols::border,
    text::{Line, Span},
    widgets::Widget,
};
use ratatui_widgets::{block::Block, borders::Borders};
use unicode_truncate::UnicodeTruncateStr;
use unicode_width::UnicodeWidthStr;

use self::{
    failure_panel::FailurePanel,
    run_timeline::{RunningRun, Timeline, TimelineRoom, timeline_room},
    screen_chrome::{Footer, Header, PasswordPopup, TotalTime},
    screen_spacing::{
        COLUMN_GAP_WIDTH, PANEL_MINIMUM_HEIGHT, RULED_ROW_HEIGHT, TEXT_ROW_HEIGHT, text_width,
    },
    stage_summary::Stages,
    tree_height_fitting::nodes_within_height,
    unit_tree::UnitTree,
};
pub use self::{
    screen_chrome::{PasswordPrompt, ShownPrompt},
    shell_handover_summary::ShellHandoverSummary,
};
use crate::{
    boot_model::{
        BootJobs, BootTreeNode, FailureKind, MilestoneRow, UnitKind, UnitStatus,
        boot_origin::BootOrigin,
    },
    screen_glyphs::Glyphs,
    screen_settings::{color_scheme::Colors, config_file::Timing},
};

const MIN_TIMELINE_HEIGHT: u16 = RULED_ROW_HEIGHT + PANEL_MINIMUM_HEIGHT;
const ENDED_TRUNK: &str = "   ";

const ELAPSED: SpanPrinter = SpanPrinter::new()
    .designator(Designator::Compact)
    .spacing(Spacing::None)
    .fractional(Some(FractionalUnit::Second))
    .precision(Some(1));

const RUNNING_ELAPSED: SpanPrinter = ELAPSED.precision(Some(2));

const WHOLE_UNITS: SpanPrinter = SpanPrinter::new()
    .designator(Designator::Compact)
    .spacing(Spacing::None);

pub struct BootView<'a> {
    pub boot_jobs: &'a BootJobs,
    pub boot_projection: &'a BootProjection,
    pub screen_timing: &'a Timing,
    pub screen_look: ScreenLook,
    pub drawn_at: Duration,
    pub boot_origin: &'a BootOrigin,
    pub password_prompt: ShownPrompt<'a>,
}

pub struct ScreenLook {
    pub screen_colors: Colors,
    pub glyph_table: Rc<Glyphs>,
}

fn failures_with_own_cause<'a>(state: &'a BootJobs, look: &'a ScreenLook) -> FailurePanel<'a> {
    FailurePanel {
        newest_first: state
            .failed
            .iter()
            .rev()
            .filter(|failed| failed.kind != FailureKind::DependencyFailed)
            .collect(),
        colors: &look.screen_colors.failures,
        glyphs: &look.glyph_table,
    }
}

impl BootView<'_> {
    pub fn paint(self, palette: console_palette::ConsolePalette, buffer: &mut Buffer) {
        let area = buffer.area;
        self.render(area, buffer);
        palette.fit_frame(buffer);
    }

    fn timeline(&self) -> Timeline<'_> {
        let mut running: Vec<RunningRun> = BootTreeNode::depth_first(&self.boot_projection.forest)
            .filter_map(|node| match node {
                BootTreeNode::Unit {
                    unit,
                    unit_status:
                        UnitStatus::Running {
                            queued_at, since, ..
                        },
                    ..
                } if unit.unit_kind != UnitKind::Target => Some(RunningRun {
                    label: &unit.display_label,
                    queued_at: *queued_at,
                    since: *since,
                }),
                BootTreeNode::Unit { .. } | BootTreeNode::Stage { .. } => None,
            })
            .collect();
        running.sort_by_key(|run| run.since);
        Timeline {
            origin: self.boot_jobs.origin,
            now: self.drawn_at,
            root_switches: self
                .boot_jobs
                .finished_stages
                .iter()
                .map(|stage| stage.reached_at)
                .collect(),
            milestones: &self.boot_projection.milestones,
            finished: self
                .boot_jobs
                .finished_runs
                .iter()
                .filter(|run| {
                    run.finished_at
                        .checked_sub(run.started_at)
                        .expect("a run is recorded only when it finished after it started")
                        >= self.screen_timing.hide_runs_shorter_than
                })
                .collect(),
            running,
            colors: &self.screen_look.screen_colors.timeline,
            glyphs: &self.screen_look.glyph_table,
        }
    }
}

impl Widget for BootView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let forest = &self.boot_projection.forest;
        let pending_count = BootTreeNode::depth_first(forest).count();
        let header = Header {
            origin: self.boot_origin,
            total: if self.boot_jobs.finished_stages.is_empty() {
                TotalTime::Hidden
            } else {
                TotalTime::Shown(
                    self.drawn_at
                        .checked_sub(self.boot_jobs.origin)
                        .expect("the screen clock never runs behind a reported timestamp"),
                )
            },
            colors: &self.screen_look.screen_colors.header,
            glyphs: &self.screen_look.glyph_table,
        };
        let stages = Stages {
            state: self.boot_jobs,
            now: self.drawn_at,
            colors: &self.screen_look.screen_colors.stages,
            glyphs: &self.screen_look.glyph_table,
        };
        let timeline = self.timeline();
        let failure_panel = failures_with_own_cause(self.boot_jobs, &self.screen_look);
        let footer = Footer {
            tally: self.boot_jobs.tally(),
            colors: &self.screen_look.screen_colors.footer,
            glyphs: &self.screen_look.glyph_table,
        };
        let [header_area, stage_area, body_area, footer_area] = area.layout(&Layout::vertical([
            Length(TEXT_ROW_HEIGHT),
            Length(stages.height()),
            Fill(1),
            Length(RULED_ROW_HEIGHT),
        ]));
        let heights = Heights::share(
            body_area,
            UnitTree::table_height(pending_count, 0),
            failure_panel.height(),
            match timeline_room(body_area) {
                TimelineRoom::Fits => timeline.height(),
                TimelineRoom::TooNarrow => 0,
            },
        );
        let [tree_room, failure_area, timeline_area] = body_area.layout(&Layout::vertical([
            Length(heights.tree),
            Length(heights.failures),
            Length(heights.timeline),
        ]));
        let [_, tree_row_room] =
            tree_room.layout(&Layout::vertical([Length(TEXT_ROW_HEIGHT), Fill(1)]));
        let fitted_nodes = nodes_within_height(forest, usize::from(tree_row_room.height));
        let tree = UnitTree {
            phase: stages.current_phase(),
            tree_nodes: &fitted_nodes,
            hidden: pending_count - shown_units(&fitted_nodes),
            now: self.drawn_at,
            hide_runs_shorter_than: self.screen_timing.hide_runs_shorter_than,
            colors: &self.screen_look.screen_colors.tree,
            glyphs: &self.screen_look.glyph_table,
        };
        let [tree_area, _] = tree_room.layout(&Layout::vertical([Length(tree.height()), Fill(1)]));

        header.render(header_area, buf);
        stages.render(stage_area, buf);
        tree.render(tree_area, buf);
        if heights.failures > 0 {
            failure_panel.render(failure_area, buf);
        }
        if heights.timeline > 0 {
            timeline.render(timeline_area, buf);
        }
        footer.render(footer_area, buf);
        if let ShownPrompt::Asking(asking) = &self.password_prompt {
            PasswordPopup {
                asking,
                colors: &self.screen_look.screen_colors.password,
                glyphs: &self.screen_look.glyph_table,
            }
            .render(area, buf);
        }
    }
}

struct Heights {
    tree: u16,
    failures: u16,
    timeline: u16,
}

impl Heights {
    fn share(body_area: Rect, tree_need: u16, failures_need: u16, timeline_need: u16) -> Self {
        let [_, beside_tree_minimum] =
            body_area.layout(&Layout::vertical([Length(PANEL_MINIMUM_HEIGHT), Fill(1)]));
        let [_, beside_tree] = body_area.layout(&Layout::vertical([Length(tree_need), Fill(1)]));
        let reserved = PANEL_MINIMUM_HEIGHT
            .min(failures_need)
            .min(beside_tree_minimum.height);
        let failures = failures_need.min(beside_tree.height).max(reserved);
        let failures = if failures >= RULED_ROW_HEIGHT {
            failures
        } else {
            0
        };
        let [_, leftover] = beside_tree.layout(&Layout::vertical([Length(failures), Fill(1)]));
        let timeline = if leftover.height >= MIN_TIMELINE_HEIGHT {
            timeline_need.min(leftover.height)
        } else {
            0
        };
        Self {
            tree: body_area.height - failures - timeline,
            failures,
            timeline,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BootProjection {
    pub forest: Vec<BootTreeNode>,
    pub milestones: Vec<MilestoneRow>,
}

#[must_use]
pub fn project_boot(state: &BootJobs, timing: &Timing, now: Duration) -> BootProjection {
    #[expect(
        clippy::disallowed_methods,
        reason = "early in boot, before the keep window has passed, every finished unit is still kept"
    )]
    let keep_finished_after = now.saturating_sub(timing.keep_finished_units_for);
    BootProjection {
        forest: state.waiting_forest(keep_finished_after),
        milestones: state.milestones(),
    }
}

fn rule(
    color: Color,
    frame: &'static border::Set<'static>,
    corner: &'static str,
    title: Line<'static>,
) -> Block<'static> {
    let titled: Vec<Span<'static>> = once(Span::styled(corner, color))
        .chain(title.spans)
        .collect();
    Block::new()
        .borders(Borders::TOP)
        .border_set(*frame)
        .border_style(color)
        .title(Line::from(titled))
}

fn shown_units(fitted_nodes: &[BootTreeNode]) -> usize {
    BootTreeNode::depth_first(fitted_nodes)
        .map(|node| match node {
            BootTreeNode::Stage { .. } => 1,
            BootTreeNode::Unit { folded_chain, .. } => 1 + folded_chain.len(),
        })
        .sum()
}

fn solved_widths(constraints: &[Constraint], width: u16) -> Rc<[Rect]> {
    Layout::horizontal(constraints)
        .spacing(COLUMN_GAP_WIDTH)
        .split(Rect::new(0, 0, width, TEXT_ROW_HEIGHT))
}

fn fit_width(text: &str, room: u16, ellipsis: &str) -> String {
    if text.width() <= usize::from(room) {
        return text.to_owned();
    }
    let [kept_room, _] = Rect::new(0, 0, room, TEXT_ROW_HEIGHT)
        .layout(&Layout::horizontal([Fill(1), Length(text_width(ellipsis))]));
    let (kept, _) = text.unicode_truncate(usize::from(kept_room.width));
    format!("{kept}{ellipsis}")
}

fn unit_count(count: usize) -> String {
    match count {
        1 => "1 unit".to_owned(),
        count => format!("{count} units"),
    }
}
