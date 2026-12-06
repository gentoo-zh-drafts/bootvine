use std::time::Duration;

use ratatui_core::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Stylize},
    text::{Line, Span},
    widgets::Widget,
};
use ratatui_widgets::paragraph::Paragraph;

use super::{ELAPSED, screen_spacing::ANNOTATION_COLUMN_WIDTH, unit_count};
use crate::{
    boot_model::{BootProgress, BootState, Root, RunEnding},
    screen_settings::{
        color_scheme::StageColors,
        font_glyphs::{Glyphs, TreeConnectors},
    },
};

const AWAITING_MANAGER: &str = "waiting for the system manager";

fn padded_phase_label(label: &str) -> String {
    format!(
        "{label:phase_width$}",
        phase_width = usize::from(ANNOTATION_COLUMN_WIDTH)
    )
}

pub(super) struct Stages<'a> {
    pub state: &'a BootState,
    pub now: Duration,
    pub colors: &'a StageColors<Color>,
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

    #[expect(
        clippy::disallowed_methods,
        reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                  arrive out of order; showing zero keeps the boot screen up where a panic would \
                  blank the console"
    )]
    fn conclusion(&self) -> Option<Conclusion<'_>> {
        if let RunEnding::ManagerExited { at } = self.state.run_ending {
            return Some(Conclusion {
                finished: "Shutdown",
                took: at.saturating_sub(self.state.origin),
                handed_to: &self.state.shutdown_successor,
            });
        }
        (self.state.progress() == BootProgress::Finished).then(|| Conclusion {
            finished: "Boot",
            took: self.now.saturating_sub(self.state.origin),
            handed_to: self
                .state
                .started_display_manager()
                .unwrap_or("the console"),
        })
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "a stage's start and the moment it was reached are separate systemd timestamps; \
                  a reordered pair shows as zero"
    )]
    fn finished_phases(&self) -> impl Iterator<Item = Line<'static>> + '_ {
        self.state.finished_stages.iter().map(|stage| {
            Line::from(vec![
                TreeConnectors::from(self.glyphs.tree)
                    .branch
                    .fg(self.colors.branches),
                padded_phase_label(stage.label).fg(self.colors.finished_label),
                format!(
                    "{} done in {}",
                    self.glyphs.stage_done_mark,
                    ELAPSED.unsigned_duration_to_string(
                        &stage.reached_at.saturating_sub(stage.started_at)
                    )
                )
                .fg(self.colors.finished_time),
                format!(
                    "{}{}",
                    self.glyphs.separator,
                    unit_count(stage.finished_units)
                )
                .fg(self.colors.unit_count),
                if stage.failed_units > 0 {
                    format!(
                        "{}{} {} failed",
                        self.glyphs.separator, self.glyphs.failed, stage.failed_units
                    )
                    .fg(self.colors.failed_count)
                    .bold()
                } else {
                    Span::default()
                },
            ])
        })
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
                "{}handing over to {}",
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
        #[expect(
            clippy::disallowed_methods,
            reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                      arrive out of order; showing zero keeps the boot screen up where a panic \
                      would blank the console"
        )]
        let elapsed = ELAPSED.unsigned_duration_to_string(&self.now.saturating_sub(started_at));
        Line::from(vec![
            TreeConnectors::from(self.glyphs.tree)
                .last_branch
                .fg(self.colors.branches),
            padded_phase_label(self.state.phase.label())
                .fg(self.colors.current)
                .bold(),
            elapsed.fg(self.colors.current),
            if self.state.root == Root::Unresolved {
                format!("{}{AWAITING_MANAGER}", self.glyphs.separator).fg(self.colors.current)
            } else {
                Span::default()
            },
        ])
    }
}

impl Widget for Stages<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let finished_phases: Vec<_> = self.finished_phases().collect();
        Paragraph::new(finished_phases).render(area, buf);
    }
}
