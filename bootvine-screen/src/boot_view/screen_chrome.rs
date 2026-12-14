use std::{iter::once, time::Duration};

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
use ratatui_widgets::{
    block::{Block, Padding},
    clear::Clear,
    paragraph::{Paragraph, Wrap},
    table::{Row, Table},
};

use super::{
    ELAPSED, rule,
    screen_spacing::{ANNOTATION_COLUMN_WIDTH, COLUMN_GAP_WIDTH, TALLY_GAP_WIDTH, text_width},
};
use crate::{
    boot_model::{
        Tally,
        boot_origin::{BootOrigin, OriginPart, OriginRole},
    },
    screen_components::{password_request::RequestHint, prompt::AnswerState},
    screen_glyphs::{Glyphs, NerdIcons, PowerlineArrow, UnitMarkers},
    screen_settings::color_scheme::{FooterColors, HeaderColors, PasswordColors},
};

const ICON_GAP: &str = "  ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeaderStyle {
    Powerline(&'static str),
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SegmentJoint {
    Opening,
    After(Color),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartPosition {
    Leading,
    Following,
}

pub(super) enum TotalTime {
    Shown(Duration),
    Hidden,
}

pub(super) struct Header<'a> {
    pub origin: &'a BootOrigin,
    pub total: TotalTime,
    pub colors: &'a HeaderColors,
    pub glyphs: &'a Glyphs,
}

impl Header<'_> {
    fn part_divider(&self) -> String {
        match self.glyphs.icons {
            NerdIcons::Covered => ICON_GAP.to_owned(),
            NerdIcons::Missing => format!(" {} ", self.glyphs.separator),
        }
    }

    fn segment_background(&self, role: OriginRole) -> Color {
        match role {
            OriginRole::Host => self.colors.host_background,
            OriginRole::System => self.colors.system_background,
            OriginRole::Generation => self.colors.generation_background,
            OriginRole::Kernel => self.colors.kernel_background,
        }
    }

    fn header_style(&self) -> HeaderStyle {
        match self.glyphs.powerline_arrow {
            PowerlineArrow::Covered(arrow) => HeaderStyle::Powerline(arrow),
            PowerlineArrow::Missing => HeaderStyle::Plain,
        }
    }

    fn powerline_origin(&self, arrow: &'static str, parts: Vec<OriginPart>) -> Line<'static> {
        let closing_arrow = parts
            .last()
            .map(|part| Span::from(arrow).fg(self.segment_background(part.role)));
        let spans: Vec<Span<'static>> = parts
            .into_iter()
            .scan(SegmentJoint::Opening, |joint, part| {
                let background = self.segment_background(part.role);
                let icon = self.glyphs.icons.origin_icon(part.role, &part.text);
                let segment = Span::from(format!(" {icon}{} ", part.text))
                    .fg(self.colors.segment_text)
                    .bg(background);
                let joined = match *joint {
                    SegmentJoint::Opening => vec![segment.bold()],
                    SegmentJoint::After(previous_background) => vec![
                        Span::from(arrow).fg(previous_background).bg(background),
                        segment,
                    ],
                };
                *joint = SegmentJoint::After(background);
                Some(joined)
            })
            .flatten()
            .chain(closing_arrow)
            .collect();
        Line::from(spans)
    }

    fn plain_origin(&self, parts: Vec<OriginPart>) -> Line<'static> {
        let divider = self.part_divider();
        let spans: Vec<Span<'static>> = parts
            .into_iter()
            .scan(PartPosition::Leading, |position, part| {
                let icon = self
                    .glyphs
                    .icons
                    .origin_icon(part.role, &part.text)
                    .fg(self.colors.separators);
                let text = Span::from(part.text).fg(self.colors.origin);
                let placed = match *position {
                    PartPosition::Leading => vec![icon, text.bold()],
                    PartPosition::Following => {
                        vec![divider.clone().fg(self.colors.separators), icon, text]
                    }
                };
                *position = PartPosition::Following;
                Some(placed)
            })
            .flatten()
            .collect();
        Line::from(spans)
    }

    fn origin(&self) -> Line<'static> {
        let parts = self.origin.parts();
        match self.header_style() {
            HeaderStyle::Powerline(arrow) => self.powerline_origin(arrow, parts),
            HeaderStyle::Plain => self.plain_origin(parts),
        }
    }
}

impl Widget for Header<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [origin_area, total_area] = area.layout(&Layout::horizontal([
            Fill(1),
            Length(ANNOTATION_COLUMN_WIDTH),
        ]));
        self.origin().render(origin_area, buf);
        if let TotalTime::Shown(total) = self.total {
            Line::from(ELAPSED.unsigned_duration_to_string(&total))
                .fg(self.colors.total_time)
                .bold()
                .right_aligned()
                .render(total_area, buf);
        }
    }
}

pub(super) struct Footer<'a> {
    pub tally: Tally,
    pub colors: &'a FooterColors,
    pub glyphs: &'a Glyphs,
}

impl Footer<'_> {
    fn failed_style(&self) -> Style {
        if self.tally.failed > 0 {
            Style::from(self.colors.failed).bold()
        } else {
            Style::from(self.colors.no_failures)
        }
    }

    fn waiting_mark(&self) -> String {
        match self.glyphs.unit_markers {
            UnitMarkers::Bare { waiting } => format!("{waiting} "),
            UnitMarkers::Bracketed => self.glyphs.icons.waiting_icon(),
        }
    }

    fn summary_cells(&self) -> Vec<Span<'static>> {
        let divider = || Span::from(self.glyphs.separator).fg(self.colors.rule);
        vec![
            Span::from(self.glyphs.sum_mark)
                .fg(self.colors.no_failures)
                .bold(),
            Span::from(format!(
                "{} {} running",
                self.glyphs.running_mark, self.tally.running
            ))
            .fg(self.colors.running),
            divider(),
            Span::from(format!("{} {} done", self.glyphs.done, self.tally.done))
                .fg(self.colors.done),
            divider(),
            Span::from(format!(
                "{}{} waiting",
                self.waiting_mark(),
                self.tally.waiting
            ))
            .fg(self.colors.waiting),
            divider(),
            Span::styled(
                format!("{} {} failed", self.glyphs.failed, self.tally.failed),
                self.failed_style(),
            ),
        ]
    }

    fn tally_cells(&self) -> Vec<Span<'static>> {
        vec![
            format!("{} {} done", self.glyphs.done, self.tally.done).fg(self.colors.done),
            format!(
                "{}{} running",
                self.glyphs.icons.running_icon(),
                self.tally.running
            )
            .fg(self.colors.running),
            format!(
                "{}{} waiting",
                self.glyphs.icons.waiting_icon(),
                self.tally.waiting
            )
            .fg(self.colors.waiting),
            Span::styled(
                format!("{} {} failed", self.glyphs.failed, self.tally.failed),
                self.failed_style(),
            ),
        ]
    }
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (cells, gap) = if self.glyphs.sum_mark.is_empty() {
            (self.tally_cells(), TALLY_GAP_WIDTH)
        } else {
            (self.summary_cells(), COLUMN_GAP_WIDTH)
        };
        let block = rule(self.colors.rule, self.glyphs.frame, "", Line::default());
        let inner = block.inner(area);
        block.render(area, buf);
        let widths: Vec<_> = cells
            .iter()
            .map(|cell| Length(text_width(&cell.content)))
            .collect();
        Table::new([Row::new(cells)], widths)
            .column_spacing(gap)
            .render(inner, buf);
    }
}

pub struct PasswordPrompt<'a> {
    pub message: &'a str,
    pub hint: &'a RequestHint,
    pub input: String,
    pub answer: AnswerState,
}

pub enum ShownPrompt<'a> {
    Asking(PasswordPrompt<'a>),
    Hidden,
}

pub(super) struct PasswordPopup<'a> {
    pub asking: &'a PasswordPrompt<'a>,
    pub colors: &'a PasswordColors,
    pub glyphs: &'a Glyphs,
}

impl PasswordPopup<'_> {
    const MIN_WIDTH: u16 = 40;

    fn input(&self) -> Line<'static> {
        match self.asking.answer {
            AnswerState::Sent => {
                Line::from(format!("Checking{}", self.glyphs.ellipsis).fg(self.colors.checking))
            }
            AnswerState::Typing => Line::from(vec![
                "> ".fg(self.colors.frame),
                format!("{}_", self.asking.input).fg(self.colors.message),
            ]),
        }
    }

    fn paragraph(&self) -> Paragraph<'_> {
        let message = Line::from(self.asking.message.fg(self.colors.message).bold());
        let hint = match self.asking.hint {
            RequestHint::Shown(hint) => vec![Line::from(hint.as_str().fg(self.colors.hint))],
            RequestHint::Hidden => Vec::new(),
        };
        let lines: Vec<Line> = once(message)
            .chain(hint)
            .chain(once(Line::default()))
            .chain(once(self.input()))
            .collect();
        Paragraph::new(lines).wrap(Wrap { trim: false }).block(
            Block::bordered()
                .border_set(*self.glyphs.frame)
                .border_style(self.colors.frame)
                .padding(Padding::horizontal(2))
                .title(
                    format!(" {}Password ", self.glyphs.icons.lock_icon())
                        .fg(self.colors.frame)
                        .bold(),
                )
                .title_bottom(
                    Line::from(
                        format!(" Enter unlock {} Ctrl+U clear ", self.glyphs.separator)
                            .fg(self.colors.hint),
                    )
                    .right_aligned(),
                ),
        )
    }
}

impl Widget for PasswordPopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        buf.set_style(area, Style::new().fg(self.colors.backdrop));
        let paragraph = self.paragraph();
        let wanted_width = u16::try_from(paragraph.line_width().min(usize::from(u16::MAX)))
            .expect("the width is capped at u16::MAX")
            .max(Self::MIN_WIDTH);
        let popup_columns = area.centered_horizontally(Constraint::Length(wanted_width));
        let height = u16::try_from(
            paragraph
                .line_count(popup_columns.width)
                .min(usize::from(u16::MAX)),
        )
        .expect("the height is capped at u16::MAX");
        let popup = popup_columns.centered_vertically(Constraint::Length(height));
        Clear.render(popup, buf);
        paragraph.render(popup, buf);
    }
}
