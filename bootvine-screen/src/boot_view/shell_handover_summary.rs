use std::time::Duration;

use ratatui_core::{
    buffer::Buffer,
    layout::{Constraint::Length, Layout, Rect},
    widgets::Widget,
};

use super::{
    ScreenLook, failures_with_own_cause,
    screen_chrome::{Footer, Header, TotalTime},
    screen_spacing::{RULED_ROW_HEIGHT, TEXT_ROW_HEIGHT},
    stage_summary::Stages,
};
use crate::boot_model::{BootJobs, boot_origin::BootOrigin};

pub struct ShellHandoverSummary<'a> {
    pub boot_jobs: &'a BootJobs,
    pub screen_look: ScreenLook,
    pub drawn_at: Duration,
    pub boot_origin: &'a BootOrigin,
}

impl ShellHandoverSummary<'_> {
    fn stages(&self) -> Stages<'_> {
        Stages {
            state: self.boot_jobs,
            now: self.drawn_at,
            colors: &self.screen_look.resolved_colors.stages,
            glyphs: &self.screen_look.glyph_table,
        }
    }

    #[must_use]
    pub fn height(&self) -> u16 {
        TEXT_ROW_HEIGHT
            + self.stages().height()
            + failures_with_own_cause(self.boot_jobs, &self.screen_look).height()
            + RULED_ROW_HEIGHT
    }
}

impl Widget for ShellHandoverSummary<'_> {
    #[expect(
        clippy::disallowed_methods,
        reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                  arrive out of order; showing zero keeps the boot screen up where a panic would \
                  blank the console"
    )]
    fn render(self, area: Rect, buf: &mut Buffer) {
        let stages = self.stages();
        let failure_panel = failures_with_own_cause(self.boot_jobs, &self.screen_look);
        let failure_height = failure_panel.height();
        let [header_area, stage_area, failure_area, footer_area] =
            area.layout(&Layout::vertical([
                Length(TEXT_ROW_HEIGHT),
                Length(stages.height()),
                Length(failure_height),
                Length(RULED_ROW_HEIGHT),
            ]));
        Header {
            origin: self.boot_origin,
            total: TotalTime::Shown(self.drawn_at.saturating_sub(self.boot_jobs.origin)),
            colors: &self.screen_look.resolved_colors.header,
            glyphs: &self.screen_look.glyph_table,
        }
        .render(header_area, buf);
        stages.render(stage_area, buf);
        if failure_height > 0 {
            failure_panel.render(failure_area, buf);
        }
        Footer {
            tally: self.boot_jobs.tally(),
            colors: &self.screen_look.resolved_colors.footer,
            glyphs: &self.screen_look.glyph_table,
        }
        .render(footer_area, buf);
    }
}
