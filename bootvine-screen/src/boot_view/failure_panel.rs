use std::iter::once;

use ratatui_core::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Stylize},
    text::Line,
    widgets::Widget,
};
use ratatui_widgets::paragraph::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::{
    fit_width, rule,
    screen_spacing::{TEXT_GAP, TEXT_INDENT, TEXT_ROW_HEIGHT},
};
use crate::{
    boot_model::{FailedUnit, FailureCause, FailureExplanation, JournalExcerpt},
    screen_glyphs::Glyphs,
    screen_settings::color_scheme::FailureColors,
};

pub(super) struct FailurePanel<'a> {
    pub newest_first: Vec<&'a FailedUnit>,
    pub colors: &'a FailureColors<Color>,
    pub glyphs: &'a Glyphs,
}

const UNREADABLE_JOURNAL: &str = "the journal of this unit could not be read";

fn log_lines(failed: &FailedUnit) -> Vec<&str> {
    match &failed.explanation {
        FailureExplanation::Explained(FailureCause {
            journal_excerpt: JournalExcerpt::Lines(lines),
            ..
        }) => lines.iter().map(String::as_str).collect(),
        FailureExplanation::Explained(FailureCause {
            journal_excerpt: JournalExcerpt::Unreadable,
            ..
        }) => vec![UNREADABLE_JOURNAL],
        FailureExplanation::Unexplained | FailureExplanation::Reasoned(_) => Vec::new(),
    }
}

impl FailurePanel<'_> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a panel taller than the terminal is cut by layout anyway, so the height caps at \
                  u16::MAX"
    )]
    pub(super) fn height(&self) -> u16 {
        if self.newest_first.is_empty() {
            return 0;
        }
        let rows: usize = self
            .newest_first
            .iter()
            .map(|failed| 1 + log_lines(failed).len())
            .sum();
        u16::try_from(rows.min(usize::from(u16::MAX)))
            .expect("the height is capped at u16::MAX")
            .saturating_add(TEXT_ROW_HEIGHT)
    }

    fn headline(&self, failed: &FailedUnit, width: usize) -> Line<'static> {
        let marker = format!("{} ", self.glyphs.failed);
        #[expect(
            clippy::disallowed_methods,
            reason = "a terminal narrower than the marker leaves no room for the label, which \
                      fit_width renders as nothing"
        )]
        let label_room = width.saturating_sub(marker.width());
        let label = fit_width(&failed.label, label_room, self.glyphs.ellipsis);
        #[expect(
            clippy::disallowed_methods,
            reason = "when the label fills the line there is no room left for the reason"
        )]
        let reason_room = label_room.saturating_sub(label.width() + TEXT_GAP.width());
        let reason = match &failed.explanation {
            FailureExplanation::Explained(FailureCause { reason, .. })
            | FailureExplanation::Reasoned(reason)
                if reason_room > 0 =>
            {
                fit_width(reason, reason_room, self.glyphs.ellipsis)
            }
            _ => String::new(),
        };
        let reason_span =
            (!reason.is_empty()).then(|| format!("{TEXT_GAP}{reason}").fg(self.colors.reason));
        [
            marker.fg(self.colors.unit),
            label.fg(self.colors.unit).bold(),
        ]
        .into_iter()
        .chain(reason_span)
        .collect()
    }

    fn block(&self, failed: &FailedUnit, width: usize) -> Vec<Line<'static>> {
        #[expect(
            clippy::disallowed_methods,
            reason = "a terminal narrower than the indent leaves no room for log lines"
        )]
        let log_room = width.saturating_sub(TEXT_INDENT.width());
        once(self.headline(failed, width))
            .chain(log_lines(failed).into_iter().map(|line| {
                format!(
                    "{TEXT_INDENT}{}",
                    fit_width(line, log_room, self.glyphs.ellipsis)
                )
                .fg(self.colors.log)
                .into()
            }))
            .collect()
    }

    fn lines_within(&self, rows: usize, width: usize) -> Vec<Line<'static>> {
        if self.newest_first.len() > rows {
            return self.headlines_with_overflow(rows, width);
        }
        let mut spare_rows = rows - self.newest_first.len();
        self.newest_first
            .iter()
            .flat_map(|failed| {
                let mut block = self.block(failed, width);
                let kept_log_lines = (block.len() - 1).min(spare_rows);
                spare_rows -= kept_log_lines;
                block.truncate(1 + kept_log_lines);
                block
            })
            .collect()
    }

    fn headlines_with_overflow(&self, rows: usize, width: usize) -> Vec<Line<'static>> {
        let Some(headline_rows) = rows.checked_sub(1) else {
            return Vec::new();
        };
        let hidden = self.newest_first.len() - headline_rows;
        self.newest_first
            .iter()
            .take(headline_rows)
            .map(|failed| self.headline(failed, width))
            .chain(once(
                Line::from(format!("{} {hidden} more failed", self.glyphs.ellipsis))
                    .fg(self.colors.overflow),
            ))
            .collect()
    }
}

impl Widget for FailurePanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = rule(
            self.colors.rule,
            self.glyphs.frame,
            self.glyphs.rule_corner,
            Line::from(" Failures ".fg(self.colors.title).bold()),
        );
        let inner = block.inner(area);
        block.render(area, buf);
        Paragraph::new(self.lines_within(usize::from(inner.height), usize::from(inner.width)))
            .render(inner, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        boot_model::{FailureCause, FailureKind},
        boot_view::console_palette::ConsolePalette,
        screen_settings::color_scheme::ColorSettings,
    };

    fn explained(label: &str, log_lines: &[&str]) -> FailedUnit {
        FailedUnit {
            unit: format!("{label}.service"),
            label: label.to_owned(),
            kind: FailureKind::Broke,
            explanation: FailureExplanation::Explained(FailureCause {
                reason: "exited with status 1".to_owned(),
                journal_excerpt: JournalExcerpt::Lines(
                    log_lines.iter().map(ToString::to_string).collect(),
                ),
            }),
        }
    }

    fn panel_text(failures: &[FailedUnit], rows: usize) -> Vec<String> {
        FailurePanel {
            newest_first: failures.iter().collect(),
            colors: &ColorSettings::default()
                .resolved(ConsolePalette::Terminal)
                .failures,
            glyphs: &Glyphs::default(),
        }
        .lines_within(rows, 60)
        .iter()
        .map(ToString::to_string)
        .collect()
    }

    #[test]
    fn the_newest_failure_keeps_its_lines_and_older_ones_shrink_to_a_headline() {
        let failures = [
            explained("web", &["bind: address in use", "giving up"]),
            explained("db", &["disk full"]),
            explained("cache", &["no memory"]),
        ];
        assert_eq!(
            panel_text(&failures, 5),
            [
                "× web  exited with status 1",
                "   bind: address in use",
                "   giving up",
                "× db  exited with status 1",
                "× cache  exited with status 1",
            ]
        );
    }

    #[test]
    fn room_left_by_the_newest_failure_goes_to_older_ones() {
        let failures = [
            explained("web", &["giving up"]),
            explained("db", &["disk full", "read-only file system"]),
            explained("cache", &["no memory"]),
        ];
        assert_eq!(
            panel_text(&failures, 6),
            [
                "× web  exited with status 1",
                "   giving up",
                "× db  exited with status 1",
                "   disk full",
                "   read-only file system",
                "× cache  exited with status 1",
            ]
        );
    }

    #[test]
    fn failures_beyond_the_room_are_counted() {
        let failures = [
            explained("web", &["giving up"]),
            explained("db", &[]),
            explained("cache", &[]),
            explained("queue", &[]),
        ];
        assert_eq!(
            panel_text(&failures, 3),
            [
                "× web  exited with status 1",
                "× db  exited with status 1",
                "… 2 more failed"
            ]
        );
    }

    #[test]
    fn an_unexplained_failure_shows_only_its_name() {
        let failures = [FailedUnit {
            explanation: FailureExplanation::Unexplained,
            ..explained("web", &[])
        }];
        assert_eq!(panel_text(&failures, 4), ["× web"]);
    }
}
