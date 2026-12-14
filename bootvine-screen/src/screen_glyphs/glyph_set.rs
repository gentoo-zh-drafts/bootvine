use std::slice;

use ratatui_core::symbols::{border, line};

use super::{glyph_tier::GlyphTier, nerd_icons::NerdIcons};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyphs {
    pub tier: GlyphTier,
    pub done: &'static str,
    pub failed: &'static str,
    pub bead: char,
    pub waiting_bead: char,
    pub growing_tip: GrowingTip,
    pub running_mark: &'static str,
    pub root_switch_mark: char,
    pub stage_current: &'static str,
    pub stage_upcoming: &'static str,
    pub ellipsis: &'static str,
    pub chain_link: &'static str,
    pub separator: &'static str,
    pub spinner: &'static [&'static str],
    pub icons: NerdIcons,
    pub tree: &'static line::Set<'static>,
    pub frame: &'static border::Set<'static>,
    pub unit_markers: UnitMarkers,
    pub rule_corner: &'static str,
    pub powerline_arrow: PowerlineArrow,
    pub sum_mark: &'static str,
    pub stage_done_mark: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowingTip {
    Eighths([char; 8]),
    Arrow(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitMarkers {
    Bare { waiting: &'static str },
    Bracketed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerlineArrow {
    Covered(&'static str),
    Missing,
}

impl Glyphs {
    pub(crate) fn drawn_symbols(&self) -> impl Iterator<Item = char> + '_ {
        let marks = [self.bead, self.waiting_bead, self.root_switch_mark];
        let texts = [
            self.done,
            self.failed,
            self.running_mark,
            self.stage_current,
            self.stage_upcoming,
            self.stage_done_mark,
            self.ellipsis,
            self.chain_link,
            self.separator,
            self.rule_corner,
            self.sum_mark,
            self.tree.vertical,
            self.tree.horizontal,
            self.tree.vertical_right,
            self.tree.bottom_left,
            self.frame.top_left,
            self.frame.top_right,
            self.frame.bottom_left,
            self.frame.bottom_right,
            self.frame.vertical_left,
            self.frame.vertical_right,
            self.frame.horizontal_top,
            self.frame.horizontal_bottom,
        ];
        let tips: &[char] = match &self.growing_tip {
            GrowingTip::Eighths(tips) => tips,
            GrowingTip::Arrow(still_going) => slice::from_ref(still_going),
        };
        let waiting_marker = match self.unit_markers {
            UnitMarkers::Bare { waiting } => waiting,
            UnitMarkers::Bracketed => "",
        };
        let powerline_arrow = match self.powerline_arrow {
            PowerlineArrow::Covered(arrow) => arrow,
            PowerlineArrow::Missing => "",
        };
        marks
            .into_iter()
            .chain(texts.into_iter().flat_map(str::chars))
            .chain(self.spinner.iter().flat_map(|frame| frame.chars()))
            .chain(tips.iter().copied())
            .chain(waiting_marker.chars())
            .chain(powerline_arrow.chars())
            .chain(self.icons.drawn_symbols())
    }
}
