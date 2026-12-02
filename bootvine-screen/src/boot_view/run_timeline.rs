use std::{cmp::Reverse, iter::once, time::Duration};

use ratatui_core::{
    buffer::Buffer,
    layout::{
        Constraint::{Fill, Length},
        Layout, Rect,
    },
    style::{Color, Stylize},
    symbols::Marker,
    text::{Line, Span},
    widgets::Widget,
};
use ratatui_widgets::{
    canvas::{Canvas, Line as Stroke, Points},
    paragraph::Paragraph,
};

use super::{
    WHOLE_UNITS, fit_width, rule,
    screen_spacing::{
        ANNOTATION_COLUMN_WIDTH, COLUMN_GAP_WIDTH, RULED_ROW_HEIGHT, TEXT_ROW_HEIGHT,
        TIMELINE_LABEL_WIDTH,
    },
    unit_count,
};
use crate::{
    boot_model::{FinishedRun, MilestoneRow, RunOutcome},
    screen_settings::{
        color_scheme::TimelineColors,
        font_glyphs::{Glyphs, GrowingTip},
    },
};

const MARK_WIDTH: u16 = 2;
const SLOWEST_RUNS_SHOWN: usize = 5;
const KERNEL_ORIGIN_LABEL: &str = "Kernel";
const AXIS_STEPS: [Duration; 12] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_mins(1),
    Duration::from_mins(2),
    Duration::from_mins(5),
    Duration::from_mins(10),
    Duration::from_mins(30),
    Duration::from_hours(1),
];

pub(super) struct Timeline<'a> {
    pub origin: Duration,
    pub now: Duration,
    pub root_switches: Vec<Duration>,
    pub milestones: &'a [MilestoneRow],
    pub finished: Vec<&'a FinishedRun>,
    pub running: Vec<RunningRun<'a>>,
    pub colors: &'a TimelineColors,
    pub glyphs: &'a Glyphs,
}

pub(super) struct RunningRun<'a> {
    pub label: &'a str,
    pub queued_at: Duration,
    pub since: Duration,
}

fn label_and_bar_areas(area: Rect) -> [Rect; 2] {
    area.layout(
        &Layout::horizontal([Length(TIMELINE_LABEL_WIDTH), Fill(1)]).spacing(COLUMN_GAP_WIDTH),
    )
}

pub(super) enum TimelineRoom {
    Fits,
    TooNarrow,
}

pub(super) fn timeline_room(area: Rect) -> TimelineRoom {
    let [_, bar_area] = label_and_bar_areas(area);
    if bar_area.width >= ANNOTATION_COLUMN_WIDTH {
        TimelineRoom::Fits
    } else {
        TimelineRoom::TooNarrow
    }
}

impl Timeline<'_> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a timeline taller than the terminal is cut by layout anyway, so the height caps \
                  at u16::MAX"
    )]
    pub(super) fn height(&self) -> u16 {
        let entries = self.milestones.len()
            + self.finished.len().min(SLOWEST_RUNS_SHOWN)
            + self.running.len();
        if entries == 0 {
            return 0;
        }
        u16::try_from(entries.min(usize::from(u16::MAX)))
            .expect("the height is capped at u16::MAX")
            .saturating_add(RULED_ROW_HEIGHT)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "an area shorter than the ruler, or filled by milestones and running units, \
                  leaves no rows for finished runs"
    )]
    fn finished_that_fit(&self, height: u16) -> Vec<&FinishedRun> {
        let bar_rows = usize::from(height.saturating_sub(RULED_ROW_HEIGHT));
        let room = bar_rows.saturating_sub(self.milestones.len() + self.running.len());
        let mut longest_first = self.finished.clone();
        longest_first
            .sort_unstable_by_key(|run| Reverse(run.finished_at.saturating_sub(run.started_at)));
        longest_first.truncate(room.min(SLOWEST_RUNS_SHOWN));
        longest_first.sort_unstable_by_key(|run| run.started_at);
        longest_first
    }

    fn milestone_entry(&self, row: &MilestoneRow) -> TimelineEntry<'static> {
        TimelineEntry {
            label: Line::styled(
                format!(
                    "{} {} ({})",
                    self.glyphs.done,
                    row.label,
                    unit_count(row.finished_units)
                ),
                self.colors.milestone,
            ),
            segments: vec![Segment {
                from: row.started_at,
                to: row.reached_at,
                symbol: self.glyphs.bead,
                color: self.colors.milestone,
            }],
            tip: EntryTip::Closed,
        }
    }

    fn finished_entry<'a>(&self, run: &'a FinishedRun) -> TimelineEntry<'a> {
        let mark = match run.outcome {
            RunOutcome::Failed => self.glyphs.failed,
            RunOutcome::Ended => self.glyphs.done,
        };
        let outcome_color = match run.outcome {
            RunOutcome::Failed => self.colors.failed,
            RunOutcome::Ended => self.colors.finished,
        };
        TimelineEntry {
            label: Line::from(vec![
                Span::styled(format!("{mark} "), outcome_color),
                self.fitted(&run.label).fg(self.colors.finished_label),
            ]),
            segments: vec![Segment {
                from: run.started_at,
                to: run.finished_at,
                symbol: self.glyphs.bead,
                color: outcome_color,
            }],
            tip: EntryTip::Closed,
        }
    }

    fn fitted(&self, label: &str) -> String {
        fit_width(
            label,
            usize::from(TIMELINE_LABEL_WIDTH - MARK_WIDTH),
            self.glyphs.ellipsis,
        )
    }

    fn running_entry(&self, run: &RunningRun) -> TimelineEntry<'static> {
        let waited = (run.since > run.queued_at).then_some(Segment {
            from: run.queued_at,
            to: run.since,
            symbol: self.glyphs.waiting_bead,
            color: self.colors.queued_bar,
        });
        let running_bar = match self.glyphs.growing_tip {
            GrowingTip::Eighths(tips) => tips[7],
            GrowingTip::Missing => self.glyphs.bead,
        };
        let ran = Segment {
            from: run.since,
            to: self.now,
            symbol: running_bar,
            color: self.colors.running,
        };
        TimelineEntry {
            label: Line::from(vec![
                format!("{} ", self.glyphs.running_mark).fg(self.colors.running),
                self.fitted(run.label).fg(self.colors.running_label),
            ]),
            segments: waited.into_iter().chain(once(ran)).collect(),
            tip: EntryTip::Growing,
        }
    }
}

impl Widget for Timeline<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = rule(
            self.colors.rule,
            self.glyphs.rule_corner,
            Line::from(" Timeline ".fg(self.colors.title).bold()),
        );
        let inner = block.inner(area);
        block.render(area, buf);
        let [label_area, bar_area] = label_and_bar_areas(inner);
        let entries: Vec<TimelineEntry> = self
            .milestones
            .iter()
            .map(|row| self.milestone_entry(row))
            .chain(
                self.finished_that_fit(area.height)
                    .into_iter()
                    .map(|run| self.finished_entry(run)),
            )
            .chain(self.running.iter().map(|row| self.running_entry(row)))
            .collect();
        let [_, entry_labels_area] =
            label_area.layout(&Layout::vertical([Length(TEXT_ROW_HEIGHT), Fill(1)]));
        Paragraph::new(
            entries
                .iter()
                .map(|entry| entry.label.clone())
                .collect::<Vec<_>>(),
        )
        .render(entry_labels_area, buf);
        let axis = TimeAxis::new(self.origin, self.now, bar_area.width);
        #[expect(
            clippy::disallowed_methods,
            reason = "an empty bar area still places labels on the first row"
        )]
        let label_row = f64::from(bar_area.height.saturating_sub(1).max(1));
        let axis_color = self.colors.axis;
        Canvas::default()
            .x_bounds(axis.bounds())
            .y_bounds([0.0, label_row])
            .paint(|ctx| {
                entries.iter().zip(1_u16..).for_each(|(entry, row)| {
                    let row_position = label_row - f64::from(row);
                    entry.segments.iter().for_each(|segment| {
                        ctx.marker(Marker::Custom(segment.symbol));
                        ctx.draw(&Stroke::new(
                            segment.from.as_secs_f64(),
                            row_position,
                            segment.to.as_secs_f64(),
                            row_position,
                            segment.color,
                        ));
                    });
                    if entry.tip == EntryTip::Growing {
                        let (tip, tip_color) = match self.glyphs.growing_tip {
                            GrowingTip::Eighths(tips) => (
                                tips[axis.eighths_into_column(self.now)],
                                self.colors.running,
                            ),
                            GrowingTip::Missing => (self.glyphs.still_going, axis_color),
                        };
                        ctx.marker(Marker::Custom(tip));
                        ctx.draw(&Points::new(
                            &[(self.now.as_secs_f64(), row_position)],
                            tip_color,
                        ));
                    }
                });
                ctx.marker(Marker::Custom(self.glyphs.root_switch_mark));
                self.root_switches.iter().for_each(|at| {
                    let switch_position = at.as_secs_f64();
                    ctx.draw(&Stroke::new(
                        switch_position,
                        0.0,
                        switch_position,
                        label_row - 1.0,
                        axis_color,
                    ));
                });
                axis.tick_offsets().for_each(|offset| {
                    let label = axis.label(offset);
                    let label_position = (axis.origin + offset)
                        .as_secs_f64()
                        .min(axis.bounds()[1] - axis.columns_to_seconds(label.len() - 1));
                    ctx.print(label_position, label_row, label.fg(axis_color));
                });
            })
            .render(bar_area, buf);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryTip {
    Closed,
    Growing,
}

struct TimelineEntry<'a> {
    label: Line<'a>,
    segments: Vec<Segment>,
    tip: EntryTip,
}

struct Segment {
    from: Duration,
    to: Duration,
    symbol: char,
    color: Color,
}

struct TimeAxis {
    origin: Duration,
    span: Duration,
    step: Duration,
    width: u16,
}

impl TimeAxis {
    fn new(origin: Duration, now: Duration, width: u16) -> Self {
        #[expect(
            clippy::disallowed_methods,
            reason = "boot timestamps mix systemd samples with this process's clock reads and can \
                      arrive out of order; showing zero keeps the boot screen up where a panic \
                      would blank the console"
        )]
        let elapsed = now.saturating_sub(origin).max(AXIS_STEPS[0]);
        let max_labels = u128::from((width / ANNOTATION_COLUMN_WIDTH).max(1));
        let step = AXIS_STEPS
            .into_iter()
            .find(|step| elapsed.as_nanos().div_ceil(step.as_nanos()) <= max_labels)
            .unwrap_or(AXIS_STEPS[AXIS_STEPS.len() - 1]);
        let steps = u32::try_from(
            elapsed
                .as_nanos()
                .div_ceil(step.as_nanos())
                .min(u128::from(u32::MAX)),
        )
        .expect("the step count is capped at u32::MAX");
        Self {
            origin,
            span: step * steps.max(1),
            step,
            width,
        }
    }

    fn bounds(&self) -> [f64; 2] {
        [
            self.origin.as_secs_f64(),
            (self.origin + self.span).as_secs_f64(),
        ]
    }

    fn eighths_into_column(&self, at: Duration) -> usize {
        #[expect(
            clippy::disallowed_methods,
            reason = "a zero-width axis still maps every instant onto its first column"
        )]
        let last_column = u128::from(self.width.saturating_sub(1).max(1));
        let span = self.span.as_nanos().max(1);
        #[expect(
            clippy::disallowed_methods,
            reason = "a run that started before the axis origin is drawn from the first column"
        )]
        let scaled = at.saturating_sub(self.origin).as_nanos() * last_column;
        usize::try_from(scaled % span * 8 / span).expect("an eighth is below eight")
    }

    fn columns_to_seconds(&self, columns: usize) -> f64 {
        #[expect(
            clippy::disallowed_methods,
            reason = "a zero-width axis still maps every instant onto its first column"
        )]
        let last_column = self.width.saturating_sub(1).max(1);
        let columns =
            u16::try_from(columns).expect("a tick label is shorter than u16::MAX columns");
        self.span.as_secs_f64() * f64::from(columns) / f64::from(last_column)
    }

    fn tick_offsets(&self) -> impl Iterator<Item = Duration> + '_ {
        (0..)
            .map(|index: u32| self.step * index)
            .take_while(|offset| *offset <= self.span)
    }

    fn label(&self, offset: Duration) -> String {
        if offset.is_zero() && self.origin.is_zero() {
            KERNEL_ORIGIN_LABEL.to_owned()
        } else {
            WHOLE_UNITS.unsigned_duration_to_string(&offset)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_fills_its_column_in_eighths() {
        let axis = TimeAxis {
            origin: Duration::ZERO,
            span: Duration::from_secs(10),
            step: Duration::from_secs(1),
            width: 11,
        };
        let eighths = |millis: u64| axis.eighths_into_column(Duration::from_millis(millis));
        assert_eq!(eighths(2000), 0);
        assert_eq!(eighths(2125), 1);
        assert_eq!(eighths(2500), 4);
        assert_eq!(eighths(2999), 7);
        assert_eq!(eighths(3000), 0);
    }
}
