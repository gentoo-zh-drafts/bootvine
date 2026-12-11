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
    pub state: &'a BootJobs,
    pub look: ScreenLook,
    pub now: Duration,
    pub origin: &'a BootOrigin,
}

impl ShellHandoverSummary<'_> {
    fn stages(&self) -> Stages<'_> {
        Stages {
            state: self.state,
            now: self.now,
            colors: &self.look.colors.stages,
            glyphs: &self.look.glyphs,
        }
    }

    #[must_use]
    pub fn height(&self) -> u16 {
        TEXT_ROW_HEIGHT
            + self.stages().height()
            + failures_with_own_cause(self.state, &self.look).height()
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
        let failure_panel = failures_with_own_cause(self.state, &self.look);
        let failure_height = failure_panel.height();
        let [header_area, stage_area, failure_area, footer_area] =
            area.layout(&Layout::vertical([
                Length(TEXT_ROW_HEIGHT),
                Length(stages.height()),
                Length(failure_height),
                Length(RULED_ROW_HEIGHT),
            ]));
        Header {
            origin: self.origin,
            total: TotalTime::Shown(self.now.saturating_sub(self.state.origin)),
            colors: &self.look.colors.header,
            glyphs: &self.look.glyphs,
        }
        .render(header_area, buf);
        stages.render(stage_area, buf);
        if failure_height > 0 {
            failure_panel.render(failure_area, buf);
        }
        Footer {
            tally: self.state.tally(),
            colors: &self.look.colors.footer,
            glyphs: &self.look.glyphs,
        }
        .render(footer_area, buf);
    }
}
