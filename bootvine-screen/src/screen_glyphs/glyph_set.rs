use std::slice;

use ratatui_core::symbols::{border, line};

use super::{glyph_tier::GlyphTier, nerd_icons::NerdIcons};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyphs {
    pub tier: GlyphTier,
    pub done: char,
    pub failed: char,
    pub bead: char,
    pub waiting_bead: char,
    pub still_going: char,
    pub growing_tip: GrowingTip,
    pub running_mark: char,
    pub root_switch_mark: char,
    pub stage_current: char,
    pub stage_upcoming: char,
    pub ellipsis: &'static str,
    pub chain_link: &'static str,
    pub separator: &'static str,
    pub spinner: &'static [char],
    pub icons: NerdIcons,
    pub tree: &'static line::Set<'static>,
    pub frame: &'static border::Set<'static>,
    pub unit_markers: UnitMarkers,
    pub rule_corner: &'static str,
    pub powerline_arrow: PowerlineArrow,
    pub sum_mark: &'static str,
    pub elapsed_mark: &'static str,
    pub stage_done_mark: char,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowingTip {
    Eighths([char; 8]),
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitMarkers {
    Bare { waiting: char },
    Bracketed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerlineArrow {
    Covered(char),
    Missing,
}

impl Glyphs {
    pub(crate) fn drawn_symbols(&self) -> impl Iterator<Item = char> + '_ {
        let marks = [
            self.done,
            self.failed,
            self.bead,
            self.waiting_bead,
            self.still_going,
            self.running_mark,
            self.root_switch_mark,
            self.stage_current,
            self.stage_upcoming,
            self.stage_done_mark,
        ];
        let texts = [
            self.ellipsis,
            self.chain_link,
            self.separator,
            self.rule_corner,
            self.sum_mark,
            self.elapsed_mark,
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
            GrowingTip::Missing => &[],
        };
        let waiting_marker: &[char] = match &self.unit_markers {
            UnitMarkers::Bare { waiting } => slice::from_ref(waiting),
            UnitMarkers::Bracketed => &[],
        };
        let arrow: &[char] = match &self.powerline_arrow {
            PowerlineArrow::Covered(arrow) => slice::from_ref(arrow),
            PowerlineArrow::Missing => &[],
        };
        marks
            .into_iter()
            .chain(texts.into_iter().flat_map(str::chars))
            .chain(self.spinner.iter().copied())
            .chain(tips.iter().copied())
            .chain(waiting_marker.iter().copied())
            .chain(arrow.iter().copied())
            .chain(self.icons.drawn_symbols())
    }
}
