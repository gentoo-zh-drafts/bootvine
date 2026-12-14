use std::iter::once;

use ratatui_core::{
    buffer::Buffer,
    layout::{
        Constraint::{Fill, Length, Max},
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
    boot_model::{FailedUnit, FailureCause, FailureExplanation, JournalExcerpt},
    screen_glyphs::Glyphs,
    screen_settings::color_scheme::FailureColors,
};

pub(super) struct FailurePanel<'a> {
    pub newest_first: Vec<&'a FailedUnit>,
    pub colors: &'a FailureColors,
    pub glyphs: &'a Glyphs,
}

enum PanelRow<'a> {
    Headline(&'a FailedUnit),
    LogLine(&'a str),
}

struct PanelRows<'a> {
    shown: Vec<PanelRow<'a>>,
    hidden_failures: usize,
}

struct ColumnWidths {
    label: u16,
    reason: u16,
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

fn failure_reason(failed: &FailedUnit) -> &str {
    match &failed.explanation {
        FailureExplanation::Explained(FailureCause { reason, .. })
        | FailureExplanation::Reasoned(reason) => reason,
        FailureExplanation::Unexplained => "",
    }
}

impl<'a> FailurePanel<'a> {
    pub(super) fn height(&self) -> u16 {
        if self.newest_first.is_empty() {
            return 0;
        }
        let rows: usize = self
            .newest_first
            .iter()
            .map(|failed| 1 + log_lines(failed).len())
            .sum();
        u16::try_from(rows.min(usize::from(u16::MAX - TEXT_ROW_HEIGHT)))
            .expect("the rows are capped below u16::MAX")
            + TEXT_ROW_HEIGHT
    }

    fn rows_within(&self, rows: usize) -> PanelRows<'a> {
        if self.newest_first.len() > rows {
            let Some(headline_rows) = rows.checked_sub(1) else {
                return PanelRows {
                    shown: Vec::new(),
                    hidden_failures: self.newest_first.len(),
                };
            };
            return PanelRows {
                shown: self
                    .newest_first
                    .iter()
                    .take(headline_rows)
                    .map(|failed| PanelRow::Headline(failed))
                    .collect(),
                hidden_failures: self.newest_first.len() - headline_rows,
            };
        }
        let mut spare_rows = rows - self.newest_first.len();
        let shown = self
            .newest_first
            .iter()
            .flat_map(|failed| {
                let kept_log_lines: Vec<&str> =
                    log_lines(failed).into_iter().take(spare_rows).collect();
                spare_rows -= kept_log_lines.len();
                once(PanelRow::Headline(failed))
                    .chain(kept_log_lines.into_iter().map(PanelRow::LogLine))
            })
            .collect();
        PanelRows {
            shown,
            hidden_failures: 0,
        }
    }

    fn column_widths(&self, width: u16) -> ColumnWidths {
        let widest_label = self
            .newest_first
            .iter()
            .map(|failed| text_width(&failed.label))
            .max()
            .unwrap_or_default();
        let solved = solved_widths(
            &[
                Length(text_width(self.glyphs.failed)),
                Max(widest_label),
                Fill(1),
            ],
            width,
        );
        ColumnWidths {
            label: solved[1].width,
            reason: solved[2].width,
        }
    }

    fn table_row(&self, panel_row: &PanelRow, widths: &ColumnWidths) -> Row<'static> {
        match panel_row {
            PanelRow::Headline(failed) => Row::new([
                Span::from(self.glyphs.failed).fg(self.colors.unit),
                fit_width(&failed.label, widths.label, self.glyphs.ellipsis)
                    .fg(self.colors.unit)
                    .bold(),
                fit_width(failure_reason(failed), widths.reason, self.glyphs.ellipsis)
                    .fg(self.colors.reason),
            ]),
            PanelRow::LogLine(line) => Row::new([
                Span::default(),
                Span::default(),
                fit_width(line, widths.reason, self.glyphs.ellipsis).fg(self.colors.log),
            ]),
        }
    }

    fn render_rows(&self, area: Rect, buf: &mut Buffer) {
        let panel_rows = self.rows_within(usize::from(area.height));
        let widths = self.column_widths(area.width);
        let table_rows: Vec<Row> = panel_rows
            .shown
            .iter()
            .map(|panel_row| self.table_row(panel_row, &widths))
            .collect();
        let table_height =
            u16::try_from(table_rows.len()).expect("the shown rows fit the panel area");
        let [table_area, overflow_area] =
            area.layout(&Layout::vertical([Length(table_height), Fill(1)]));
        Table::new(
            table_rows,
            [
                Length(text_width(self.glyphs.failed)),
                Length(widths.label),
                Length(widths.reason),
            ],
        )
        .column_spacing(COLUMN_GAP_WIDTH)
        .render(table_area, buf);
        if panel_rows.hidden_failures > 0 {
            Line::from(format!(
                "{} {} more failed",
                self.glyphs.ellipsis, panel_rows.hidden_failures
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
            Line::from(" Failures ".fg(self.colors.title).bold()),
        );
        let inner = block.inner(area);
        block.render(area, buf);
        self.render_rows(inner, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        boot_model::{FailureCause, FailureKind},
        screen_settings::color_scheme::FailureColors,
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

    fn kept_rows(failures: &[FailedUnit], rows: usize) -> Vec<String> {
        let colors = FailureColors::default();
        let glyphs = Glyphs::default();
        let panel_rows = FailurePanel {
            newest_first: failures.iter().collect(),
            colors: &colors,
            glyphs: &glyphs,
        }
        .rows_within(rows);
        panel_rows
            .shown
            .iter()
            .map(|panel_row| match panel_row {
                PanelRow::Headline(failed) => failed.label.clone(),
                PanelRow::LogLine(line) => format!("log: {line}"),
            })
            .chain(
                (panel_rows.hidden_failures > 0)
                    .then(|| format!("{} more failed", panel_rows.hidden_failures)),
            )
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
            kept_rows(&failures, 5),
            [
                "web",
                "log: bind: address in use",
                "log: giving up",
                "db",
                "cache"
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
            kept_rows(&failures, 6),
            [
                "web",
                "log: giving up",
                "db",
                "log: disk full",
                "log: read-only file system",
                "cache"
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
        assert_eq!(kept_rows(&failures, 3), ["web", "db", "2 more failed"]);
    }

    #[test]
    fn an_unexplained_failure_has_no_reason() {
        let unexplained = FailedUnit {
            explanation: FailureExplanation::Unexplained,
            ..explained("web", &[])
        };
        assert_eq!(failure_reason(&unexplained), "");
    }
}
