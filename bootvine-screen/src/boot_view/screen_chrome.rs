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
};

use super::{
    ELAPSED, rule,
    screen_spacing::{ANNOTATION_COLUMN_WIDTH, TEXT_GAP},
};
use crate::{
    boot_model::{
        Tally,
        boot_origin::{BootOrigin, OriginPart, OriginRole},
    },
    screen_settings::{
        color_scheme::{FooterColors, HeaderColors, PasswordColors},
        font_glyphs::{Glyphs, NerdIcons, PowerlineArrow, UnitMarkers},
    },
};

const ICON_GAP: &str = "  ";
const REJECTED_PASSPHRASE: &str = "Wrong passphrase, try again";

pub(super) struct Header<'a> {
    pub origin: &'a BootOrigin,
    pub total: Option<Duration>,
    pub colors: &'a HeaderColors,
    pub glyphs: &'a Glyphs,
}

impl Header<'_> {
    fn part_divider(&self) -> &'static str {
        match self.glyphs.icons {
            NerdIcons::Covered => ICON_GAP,
            NerdIcons::Missing => self.glyphs.separator,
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

    fn powerline_origin(&self, arrow: char, parts: Vec<OriginPart>) -> Line<'static> {
        let backgrounds: Vec<Color> = parts
            .iter()
            .map(|part| self.segment_background(part.role))
            .collect();
        let next_backgrounds = backgrounds
            .iter()
            .skip(1)
            .copied()
            .chain(once(Color::Reset));
        Line::from(
            parts
                .into_iter()
                .zip(backgrounds.iter().copied())
                .zip(next_backgrounds)
                .enumerate()
                .flat_map(|(index, ((part, background), next_background))| {
                    let icon = self.glyphs.icons.origin_icon(part.role, &part.text);
                    let segment = Span::from(format!(" {icon}{} ", part.text))
                        .fg(self.colors.segment_text)
                        .bg(background);
                    let segment = if index == 0 { segment.bold() } else { segment };
                    let joint = Span::from(arrow.to_string())
                        .fg(background)
                        .bg(next_background);
                    [segment, joint]
                })
                .collect::<Vec<_>>(),
        )
    }

    fn origin(&self) -> Line<'static> {
        let parts = self.origin.parts();
        let segmented = parts
            .iter()
            .all(|part| self.segment_background(part.role) != Color::Reset);
        if let (PowerlineArrow::Covered(arrow), true) = (self.glyphs.powerline_arrow, segmented) {
            return self.powerline_origin(arrow, parts);
        }
        let divider = self.part_divider();
        Line::from(
            parts
                .into_iter()
                .enumerate()
                .flat_map(|(index, part)| {
                    let separator = (index > 0).then(|| divider.fg(self.colors.separators));
                    let icon = self
                        .glyphs
                        .icons
                        .origin_icon(part.role, &part.text)
                        .fg(self.colors.separators);
                    let text = Span::from(part.text).fg(self.colors.origin);
                    let text = if index == 0 { text.bold() } else { text };
                    separator.into_iter().chain([icon, text])
                })
                .collect::<Vec<_>>(),
        )
    }
}

impl Widget for Header<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [origin_area, total_area] = area.layout(&Layout::horizontal([
            Fill(1),
            Length(ANNOTATION_COLUMN_WIDTH),
        ]));
        self.origin().render(origin_area, buf);
        if let Some(total) = self.total {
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
            Style::new().fg(self.colors.failed).bold()
        } else {
            Style::new().fg(self.colors.no_failures)
        }
    }

    fn waiting_mark(&self) -> String {
        match self.glyphs.unit_markers {
            UnitMarkers::Bare { waiting } => format!("{waiting} "),
            UnitMarkers::Bracketed => self.glyphs.icons.waiting_icon().to_owned(),
        }
    }

    fn summary_line(&self) -> Line<'static> {
        let divider = Span::from(self.glyphs.separator).fg(self.colors.rule);
        let counts = [
            Span::from(format!(
                "{} {} running",
                self.glyphs.running_mark, self.tally.running
            ))
            .fg(self.colors.running),
            Span::from(format!("{} {} done", self.glyphs.done, self.tally.done))
                .fg(self.colors.done),
            Span::from(format!(
                "{}{} waiting",
                self.waiting_mark(),
                self.tally.waiting
            ))
            .fg(self.colors.waiting),
            Span::styled(
                format!("{} {} failed", self.glyphs.failed, self.tally.failed),
                self.failed_style(),
            ),
        ];
        let separated = counts.into_iter().enumerate().flat_map(|(index, count)| {
            (index > 0)
                .then(|| divider.clone())
                .into_iter()
                .chain(once(count))
        });
        Line::from(
            once(
                Span::from(self.glyphs.sum_mark)
                    .fg(self.colors.no_failures)
                    .bold(),
            )
            .chain(separated)
            .collect::<Vec<_>>(),
        )
    }

    fn tally_line(&self) -> Line<'static> {
        Line::from(vec![
            format!("{} {} done", self.glyphs.done, self.tally.done).fg(self.colors.done),
            format!(
                "{TEXT_GAP}{}{} running",
                self.glyphs.icons.running_icon(),
                self.tally.running
            )
            .fg(self.colors.running),
            format!(
                "{TEXT_GAP}{}{} waiting",
                self.glyphs.icons.waiting_icon(),
                self.tally.waiting
            )
            .fg(self.colors.waiting),
            Span::styled(
                format!(
                    "{TEXT_GAP}{} {} failed",
                    self.glyphs.failed, self.tally.failed
                ),
                self.failed_style(),
            ),
        ])
    }
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let line = if self.glyphs.sum_mark.is_empty() {
            self.tally_line()
        } else {
            self.summary_line()
        };
        Paragraph::new(line)
            .block(rule(self.colors.rule, "", Line::default()))
            .render(area, buf);
    }
}

pub struct PasswordPrompt<'a> {
    pub message: &'a str,
    pub hint: Option<&'a str>,
    pub input: String,
    pub sent: bool,
    pub rejected: bool,
}

pub(super) struct PasswordPopup<'a> {
    pub asking: &'a PasswordPrompt<'a>,
    pub colors: &'a PasswordColors,
    pub glyphs: &'a Glyphs,
}

impl PasswordPopup<'_> {
    const MIN_WIDTH: u16 = 40;

    fn input(&self) -> Line<'static> {
        if self.asking.sent {
            Line::from(format!("Checking{}", self.glyphs.ellipsis).fg(self.colors.checking))
        } else {
            Line::from(vec![
                "> ".fg(self.colors.frame),
                format!("{}_", self.asking.input).fg(self.colors.message),
            ])
        }
    }

    fn paragraph(&self) -> Paragraph<'_> {
        let message = Line::from(self.asking.message.fg(self.colors.message).bold());
        let hint = self
            .asking
            .hint
            .map(|hint| Line::from(hint.fg(self.colors.hint)));
        let rejection = (self.asking.rejected && !self.asking.sent)
            .then(|| Line::from(REJECTED_PASSPHRASE.fg(self.colors.rejected).bold()));
        let lines: Vec<Line> = once(message)
            .chain(hint)
            .chain(once(Line::default()))
            .chain(rejection)
            .chain(once(self.input()))
            .collect();
        Paragraph::new(lines).wrap(Wrap { trim: false }).block(
            Block::bordered()
                .border_style(self.colors.frame)
                .padding(Padding::horizontal(2))
                .title(
                    format!(" {}Password ", self.glyphs.icons.lock_icon())
                        .fg(self.colors.frame)
                        .bold(),
                )
                .title_bottom(
                    Line::from(
                        format!(" Enter unlock{}Ctrl+U clear ", self.glyphs.separator)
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
        let width = u16::try_from(paragraph.line_width())
            .unwrap_or(u16::MAX)
            .max(Self::MIN_WIDTH)
            .min(area.width);
        let height = u16::try_from(paragraph.line_count(width)).unwrap_or(u16::MAX);
        let popup = area.centered(Constraint::Length(width), Constraint::Length(height));
        Clear.render(popup, buf);
        paragraph.render(popup, buf);
    }
}
