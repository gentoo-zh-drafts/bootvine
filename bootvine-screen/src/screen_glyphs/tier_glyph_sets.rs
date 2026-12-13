use ratatui_core::symbols::{border, line};

use super::{
    glyph_set::{Glyphs, GrowingTip, PowerlineArrow, UnitMarkers},
    glyph_tier::GlyphTier,
    nerd_icons::NerdIcons,
};

const NERD_FONT_CHECK: char = '\u{f00c}';
const NERD_FONT_TIMES: char = '\u{f00d}';
const NERD_FONT_PLAY: char = '\u{f04b}';
const NERD_FONT_PAUSE: char = '\u{f04c}';
const NERD_FONT_FILLED_CIRCLE: char = '\u{f111}';
const NERD_FONT_EMPTY_CIRCLE: char = '\u{f10c}';
const NERD_FONT_SPINNER: [char; 6] = [
    '\u{ee06}', '\u{ee07}', '\u{ee08}', '\u{ee09}', '\u{ee0a}', '\u{ee0b}',
];
const PLAIN_SPINNER: [char; 4] = ['|', '/', '-', '\\'];
const HEAVY_PROGRESS_TIP: [char; 8] = ['╸', '╸', '╸', '╸', '╸', '╸', '╸', '━'];
const ASCII_TREE_LINES: line::Set<'static> = line::Set {
    vertical: "|",
    horizontal: "-",
    top_right: "+",
    top_left: "+",
    bottom_right: "+",
    bottom_left: "`",
    vertical_left: "+",
    vertical_right: "|",
    horizontal_down: "+",
    horizontal_up: "+",
    cross: "+",
};

const CODE_PAGE_FRAME: border::Set<'static> = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "│",
    vertical_right: "│",
    horizontal_top: "─",
    horizontal_bottom: "─",
};
const ASCII_FRAME: border::Set<'static> = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

pub(super) const NERD_FONT_GLYPHS: Glyphs = Glyphs {
    tier: GlyphTier::NerdFont,
    done: NERD_FONT_CHECK,
    failed: NERD_FONT_TIMES,
    bead: '━',
    waiting_bead: '─',
    still_going: NERD_FONT_PLAY,
    growing_tip: GrowingTip::Eighths(HEAVY_PROGRESS_TIP),
    running_mark: NERD_FONT_PLAY,
    root_switch_mark: '│',
    stage_current: NERD_FONT_FILLED_CIRCLE,
    stage_upcoming: NERD_FONT_EMPTY_CIRCLE,
    ellipsis: "…",
    chain_link: "─",
    separator: " \u{e0b1} ",
    spinner: &NERD_FONT_SPINNER,
    icons: NerdIcons::Covered,
    tree: &line::ROUNDED,
    frame: &border::ROUNDED,
    unit_markers: UnitMarkers::Bare {
        waiting: NERD_FONT_PAUSE,
    },
    rule_corner: "╭─",
    powerline_arrow: PowerlineArrow::Covered('\u{e0b0}'),
    sum_mark: "∑ ",
    elapsed_mark: "\u{f017} ",
    stage_done_mark: NERD_FONT_CHECK,
};

pub(super) const UNICODE_GLYPHS: Glyphs = Glyphs {
    tier: GlyphTier::Unicode,
    done: '√',
    failed: '×',
    bead: '━',
    waiting_bead: '─',
    still_going: '→',
    growing_tip: GrowingTip::Eighths(HEAVY_PROGRESS_TIP),
    running_mark: '→',
    root_switch_mark: '│',
    stage_current: '●',
    stage_upcoming: '○',
    ellipsis: "…",
    chain_link: "─",
    separator: " │ ",
    spinner: &PLAIN_SPINNER,
    icons: NerdIcons::Missing,
    tree: &line::ROUNDED,
    frame: &border::ROUNDED,
    unit_markers: UnitMarkers::Bracketed,
    rule_corner: "╭─",
    powerline_arrow: PowerlineArrow::Missing,
    sum_mark: "∑ ",
    elapsed_mark: "",
    stage_done_mark: '√',
};

pub(super) const CODE_PAGE_GLYPHS: Glyphs = Glyphs {
    tier: GlyphTier::CodePage,
    done: '+',
    failed: 'x',
    bead: '■',
    waiting_bead: '·',
    still_going: '▶',
    growing_tip: GrowingTip::Missing,
    running_mark: '▶',
    root_switch_mark: '│',
    stage_current: '■',
    stage_upcoming: '·',
    ellipsis: "...",
    chain_link: "─",
    separator: " │ ",
    spinner: &PLAIN_SPINNER,
    icons: NerdIcons::Missing,
    tree: &line::NORMAL,
    frame: &CODE_PAGE_FRAME,
    unit_markers: UnitMarkers::Bracketed,
    rule_corner: "─",
    powerline_arrow: PowerlineArrow::Missing,
    sum_mark: "",
    elapsed_mark: "",
    stage_done_mark: '■',
};

pub(super) const ASCII_GLYPHS: Glyphs = Glyphs {
    tier: GlyphTier::Ascii,
    done: '+',
    failed: 'x',
    bead: '#',
    waiting_bead: '.',
    still_going: '>',
    growing_tip: GrowingTip::Missing,
    running_mark: '>',
    root_switch_mark: '|',
    stage_current: '*',
    stage_upcoming: 'o',
    ellipsis: "...",
    chain_link: "-",
    separator: " | ",
    spinner: &PLAIN_SPINNER,
    icons: NerdIcons::Missing,
    tree: &ASCII_TREE_LINES,
    frame: &ASCII_FRAME,
    unit_markers: UnitMarkers::Bracketed,
    rule_corner: "-",
    powerline_arrow: PowerlineArrow::Missing,
    sum_mark: "",
    elapsed_mark: "",
    stage_done_mark: '#',
};
