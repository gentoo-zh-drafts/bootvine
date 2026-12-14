use ratatui_core::{
    buffer::Buffer,
    layout::{
        Constraint::{Fill, Length, Max, Min},
        Layout, Rect,
    },
    style::Stylize,
    text::{Line, Span},
    widgets::Widget,
};
use ratatui_widgets::table::{Row, Table};

use super::{
    fit_width, rule,
    screen_spacing::{COLUMN_GAP_WIDTH, TEXT_ROW_HEIGHT, text_width},
    solved_widths,
};
use crate::{
    boot_model::{
        FailedUnit, FailureCause, FailureExplanation, JournalExcerpt, JournalLine, LineSeverity,
    },
    screen_glyphs::Glyphs,
    screen_settings::color_scheme::FailureColors,
};

pub(super) struct FailurePanel<'a> {
    pub newest_first: Vec<&'a FailedUnit>,
    pub colors: &'a FailureColors,
    pub glyphs: &'a Glyphs,
}

#[derive(Debug, PartialEq, Eq)]
enum TellingLine<'a> {
    Journal {
        line: &'a JournalLine,
        reason: &'a str,
    },
    UnreadableJournal {
        reason: &'a str,
    },
    Reason(&'a str),
    Unexplained,
}

struct ShownFailures<'a> {
    shown: Vec<&'a FailedUnit>,
    hidden_failures: usize,
}

struct ColumnWidths {
    label: u16,
    telling_line: u16,
    reason: u16,
}

const UNREADABLE_JOURNAL: &str = "the journal of this unit could not be read";
const TELLING_LINE_MIN_WIDTH: u16 = 16;

fn most_severe_line(lines: &[JournalLine]) -> Option<&JournalLine> {
    [LineSeverity::Error, LineSeverity::Warning]
        .into_iter()
        .find_map(|severity| lines.iter().rev().find(|line| line.severity == severity))
        .or_else(|| lines.last())
}

fn telling_line(failed: &FailedUnit) -> TellingLine<'_> {
    match &failed.explanation {
        FailureExplanation::Explained(FailureCause {
            reason,
            journal_excerpt: JournalExcerpt::Lines(lines),
        }) => match most_severe_line(lines) {
            Some(line) => TellingLine::Journal { line, reason },
            None => TellingLine::Reason(reason),
        },
        FailureExplanation::Explained(FailureCause {
            reason,
            journal_excerpt: JournalExcerpt::Unreadable,
        }) => TellingLine::UnreadableJournal { reason },
        FailureExplanation::Reasoned(reason) => TellingLine::Reason(reason),
        FailureExplanation::Unexplained => TellingLine::Unexplained,
    }
}

fn suffix_reason<'a>(telling: &TellingLine<'a>) -> &'a str {
    match telling {
        TellingLine::Journal { reason, .. } | TellingLine::UnreadableJournal { reason } => reason,
        TellingLine::Reason(_) | TellingLine::Unexplained => "",
    }
}

impl<'a> FailurePanel<'a> {
    pub(super) fn height(&self) -> u16 {
        if self.newest_first.is_empty() {
            return 0;
        }
        u16::try_from(
            self.newest_first
                .len()
                .min(usize::from(u16::MAX - TEXT_ROW_HEIGHT)),
        )
        .expect("the rows are capped below u16::MAX")
            + TEXT_ROW_HEIGHT
    }

    fn failures_within(&self, area: Rect) -> ShownFailures<'a> {
        let table_room = if self.newest_first.len() > usize::from(area.height) {
            let [table_room, _] =
                area.layout(&Layout::vertical([Fill(1), Length(TEXT_ROW_HEIGHT)]));
            table_room
        } else {
            area
        };
        let shown: Vec<&FailedUnit> = self
            .newest_first
            .iter()
            .copied()
            .take(usize::from(table_room.height))
            .collect();
        ShownFailures {
            hidden_failures: self.newest_first.len() - shown.len(),
            shown,
        }
    }

    fn column_widths(&self, shown: &[&FailedUnit], width: u16) -> ColumnWidths {
        let widest_label = shown
            .iter()
            .map(|failed| text_width(&failed.label))
            .max()
            .unwrap_or_default();
        let widest_reason = shown
            .iter()
            .map(|failed| text_width(suffix_reason(&telling_line(failed))))
            .max()
            .unwrap_or_default();
        let solved = solved_widths(
            &[
                Length(text_width(self.glyphs.failed)),
                Max(widest_label),
                Min(TELLING_LINE_MIN_WIDTH),
                Max(widest_reason),
            ],
            width,
        );
        ColumnWidths {
            label: solved[1].width,
            telling_line: solved[2].width,
            reason: solved[3].width,
        }
    }

    fn table_row(&self, failed: &FailedUnit, widths: &ColumnWidths) -> Row<'static> {
        let fitted = |text: &str, width: u16| fit_width(text, width, self.glyphs.ellipsis);
        let telling = telling_line(failed);
        let telling_cell = match &telling {
            TellingLine::Journal { line, .. } => {
                fitted(&line.text, widths.telling_line).fg(match line.severity {
                    LineSeverity::Error => self.colors.error_line,
                    LineSeverity::Warning => self.colors.warning_line,
                    LineSeverity::Other => self.colors.log,
                })
            }
            TellingLine::UnreadableJournal { .. } => {
                fitted(UNREADABLE_JOURNAL, widths.telling_line).fg(self.colors.log)
            }
            TellingLine::Reason(reason) => fitted(reason, widths.telling_line).fg(self.colors.log),
            TellingLine::Unexplained => Span::default(),
        };
        Row::new([
            Span::from(self.glyphs.failed).fg(self.colors.unit),
            fitted(&failed.label, widths.label)
                .fg(self.colors.unit)
                .bold(),
            telling_cell,
            fitted(suffix_reason(&telling), widths.reason).fg(self.colors.reason),
        ])
    }

    fn render_rows(&self, area: Rect, buf: &mut Buffer) {
        let shown_failures = self.failures_within(area);
        let widths = self.column_widths(&shown_failures.shown, area.width);
        let table_height = u16::try_from(shown_failures.shown.len())
            .expect("the shown failures fit the panel area");
        let [table_area, overflow_area] =
            area.layout(&Layout::vertical([Length(table_height), Fill(1)]));
        Table::new(
            shown_failures
                .shown
                .iter()
                .map(|failed| self.table_row(failed, &widths)),
            [
                Length(text_width(self.glyphs.failed)),
                Length(widths.label),
                Length(widths.telling_line),
                Length(widths.reason),
            ],
        )
        .column_spacing(COLUMN_GAP_WIDTH)
        .render(table_area, buf);
        if shown_failures.hidden_failures > 0 {
            Line::from(format!(
                "{} {} more failed",
                self.glyphs.ellipsis, shown_failures.hidden_failures
            ))
            .fg(self.colors.overflow)
            .render(overflow_area, buf);
        }
    }
}

impl Widget for FailurePanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = rule(
            self.colors.rule,
            self.glyphs.frame,
            self.glyphs.rule_corner,
            Line::from(" Failed units ".fg(self.colors.title).bold()),
        );
        let inner = block.inner(area);
        block.render(area, buf);
        self.render_rows(inner, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_model::FailureKind;

    fn journal_line(severity: LineSeverity, text: &str) -> JournalLine {
        JournalLine {
            severity,
            text: text.to_owned(),
        }
    }

    fn explained(label: &str, lines: Vec<JournalLine>) -> FailedUnit {
        FailedUnit {
            unit: format!("{label}.service"),
            label: label.to_owned(),
            kind: FailureKind::Broke,
            explanation: FailureExplanation::Explained(FailureCause {
                reason: "status 1".to_owned(),
                journal_excerpt: JournalExcerpt::Lines(lines),
            }),
        }
    }

    fn told(failed: &FailedUnit) -> &str {
        match telling_line(failed) {
            TellingLine::Journal { line, .. } => &line.text,
            TellingLine::UnreadableJournal { .. } => UNREADABLE_JOURNAL,
            TellingLine::Reason(reason) => reason,
            TellingLine::Unexplained => "",
        }
    }

    #[test]
    fn the_newest_error_tells_why_a_unit_failed() {
        let failed = explained(
            "nvidia-powerd",
            vec![
                journal_line(LineSeverity::Error, "Failed to get system power limits"),
                journal_line(LineSeverity::Error, "Client has not registered"),
                journal_line(LineSeverity::Warning, "retrying"),
                journal_line(LineSeverity::Other, "shutting down"),
            ],
        );
        assert_eq!(told(&failed), "Client has not registered");
    }

    #[test]
    fn a_warning_tells_when_there_is_no_error() {
        let failed = explained(
            "web",
            vec![
                journal_line(LineSeverity::Warning, "port in use"),
                journal_line(LineSeverity::Other, "exiting"),
            ],
        );
        assert_eq!(told(&failed), "port in use");
    }

    #[test]
    fn the_last_line_tells_when_nothing_is_marked_severe() {
        let failed = explained(
            "uplink",
            vec![
                journal_line(LineSeverity::Other, "connected to upstream"),
                journal_line(LineSeverity::Other, "lost connection, giving up"),
            ],
        );
        assert_eq!(told(&failed), "lost connection, giving up");
        assert_eq!(suffix_reason(&telling_line(&failed)), "status 1");
    }

    #[test]
    fn without_journal_lines_the_reason_tells_and_no_suffix_repeats_it() {
        let failed = explained("tailscaled", Vec::new());
        assert_eq!(told(&failed), "status 1");
        assert_eq!(suffix_reason(&telling_line(&failed)), "");
    }

    #[test]
    fn failures_beyond_the_room_are_counted() {
        let failures = [
            explained("web", Vec::new()),
            explained("db", Vec::new()),
            explained("cache", Vec::new()),
            explained("queue", Vec::new()),
        ];
        let colors = FailureColors::default();
        let glyphs = Glyphs::default();
        let panel = FailurePanel {
            newest_first: failures.iter().collect(),
            colors: &colors,
            glyphs: &glyphs,
        };
        let shown_failures = panel.failures_within(Rect::new(0, 0, 60, 3));
        let shown_labels: Vec<&str> = shown_failures
            .shown
            .iter()
            .map(|failed| failed.label.as_str())
            .collect();
        assert_eq!(shown_labels, ["web", "db"]);
        assert_eq!(shown_failures.hidden_failures, 2);
        assert_eq!(
            panel
                .failures_within(Rect::new(0, 0, 60, 4))
                .hidden_failures,
            0
        );
    }
}
