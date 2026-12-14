use std::time::Duration;

use ratatui_core::{
    buffer::Buffer,
    layout::{Constraint::Length, Rect},
    style::Stylize,
    text::{Line, Span},
    widgets::Widget,
};
use ratatui_widgets::table::{Row, Table};

use super::{
    ELAPSED,
    screen_spacing::{COLUMN_GAP_WIDTH, text_width},
    unit_count,
    unit_tree::TreeConnectors,
};
use crate::{
    boot_model::{BootJobs, BootProgress, Root, RunEnding},
    screen_glyphs::Glyphs,
    screen_settings::color_scheme::StageColors,
};

const AWAITING_MANAGER: &str = "waiting for the system manager";

pub(super) struct Stages<'a> {
    pub state: &'a BootJobs,
    pub now: Duration,
    pub colors: &'a StageColors,
    pub glyphs: &'a Glyphs,
}

struct Conclusion<'a> {
    finished: &'static str,
    took: Duration,
    handed_to: &'a str,
}

impl Stages<'_> {
    pub(super) fn height(&self) -> u16 {
        u16::try_from(self.state.finished_stages.len())
            .expect("a boot passes fewer stages than a terminal has rows")
    }

    fn conclusion(&self) -> Option<Conclusion<'_>> {
        if let RunEnding::ManagerExited { at } = self.state.run_ending {
            return Some(Conclusion {
                finished: "Shutdown",
                took: at
                    .checked_sub(self.state.origin)
                    .expect("reported timestamps are kept at or after the origin"),
                handed_to: &self.state.shutdown_successor,
            });
        }
        (self.state.progress() == BootProgress::Finished).then(|| Conclusion {
            finished: "Boot",
            took: self
                .now
                .checked_sub(self.state.origin)
                .expect("the screen clock never runs behind a reported timestamp"),
            handed_to: self
                .state
                .started_display_manager()
                .unwrap_or("the console"),
        })
    }

    fn finished_stage_cells(&self) -> Vec<FinishedStageCells> {
        let connectors = TreeConnectors::from(self.glyphs.tree);
        self.state
            .finished_stages
            .iter()
            .map(|stage| FinishedStageCells {
                branch: connectors
                    .branch
                    .trim_end()
                    .to_owned()
                    .fg(self.colors.branches),
                label: stage.label.fg(self.colors.finished_label),
                done: format!(
                    "{} done in {}",
                    self.glyphs.stage_done_mark,
                    ELAPSED.unsigned_duration_to_string(
                        &stage
                            .reached_at
                            .checked_sub(stage.started_at)
                            .expect("reported timestamps are kept at or after the origin")
                    )
                )
                .fg(self.colors.finished_time),
                units_separator: Span::from(self.glyphs.separator).fg(self.colors.unit_count),
                units: unit_count(stage.finished_units).fg(self.colors.unit_count),
                failed_separator: if stage.failed_units > 0 {
                    Span::from(self.glyphs.separator).fg(self.colors.failed_count)
                } else {
                    Span::default()
                },
                failed: if stage.failed_units > 0 {
                    format!("{} {} failed", self.glyphs.failed, stage.failed_units)
                        .fg(self.colors.failed_count)
                        .bold()
                } else {
                    Span::default()
                },
            })
            .collect()
    }

    fn concluded_phase(&self, conclusion: &Conclusion) -> Line<'static> {
        Line::from(vec![
            TreeConnectors::from(self.glyphs.tree)
                .last_branch
                .fg(self.colors.branches),
            format!(
                "{} {} finished in {}",
                self.glyphs.stage_done_mark,
                conclusion.finished,
                ELAPSED.unsigned_duration_to_string(&conclusion.took)
            )
            .fg(self.colors.finished_time)
            .bold(),
            format!(
                " {} handing over to {}",
                self.glyphs.separator, conclusion.handed_to
            )
            .fg(self.colors.current),
        ])
    }

    pub(super) fn current_phase(&self) -> Line<'static> {
        if let Some(conclusion) = self.conclusion() {
            return self.concluded_phase(&conclusion);
        }
        let started_at = self
            .state
            .finished_stages
            .last()
            .map_or(self.state.origin, |stage| stage.reached_at);
        let elapsed = ELAPSED.unsigned_duration_to_string(
            &self
                .now
                .checked_sub(started_at)
                .expect("the screen clock never runs behind a reported timestamp"),
        );
        Line::from(vec![
            TreeConnectors::from(self.glyphs.tree)
                .last_branch
                .fg(self.colors.branches),
            format!("{} ", self.state.phase.label())
                .fg(self.colors.current)
                .bold(),
            elapsed.fg(self.colors.current),
            if self.state.root == Root::Unresolved {
                format!(" {} {AWAITING_MANAGER}", self.glyphs.separator).fg(self.colors.current)
            } else {
                Span::default()
            },
        ])
    }
}

impl Widget for Stages<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let stage_cells = self.finished_stage_cells();
        let widest = |cell: fn(&FinishedStageCells) -> &Span<'static>| {
            Length(
                stage_cells
                    .iter()
                    .map(|cells| text_width(&cell(cells).content))
                    .max()
                    .unwrap_or_default(),
            )
        };
        let widths = [
            widest(|cells| &cells.branch),
            widest(|cells| &cells.label),
            widest(|cells| &cells.done),
            widest(|cells| &cells.units_separator),
            widest(|cells| &cells.units),
            widest(|cells| &cells.failed_separator),
            widest(|cells| &cells.failed),
        ];
        let rows = stage_cells.into_iter().map(|cells| {
            Row::new([
                cells.branch,
                cells.label,
                cells.done,
                cells.units_separator,
                cells.units,
                cells.failed_separator,
                cells.failed,
            ])
        });
        Table::new(rows, widths)
            .column_spacing(COLUMN_GAP_WIDTH)
            .render(area, buf);
    }
}

struct FinishedStageCells {
    branch: Span<'static>,
    label: Span<'static>,
    done: Span<'static>,
    units_separator: Span<'static>,
    units: Span<'static>,
    failed_separator: Span<'static>,
    failed: Span<'static>,
}
