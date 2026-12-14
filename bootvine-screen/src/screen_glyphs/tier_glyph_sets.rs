use nf_icons::nf;
use ratatui_core::symbols::{border, line};
use unicode_names2_macros::named_char;

use super::{
    glyph_set::{Glyphs, GrowingTip, PowerlineArrow, UnitMarkers},
    glyph_tier::GlyphTier,
    nerd_icons::NerdIcons,
};

const NERD_FONT_CHECK: &str = nf!("nf-fa-check");
const NERD_FONT_XMARK: &str = nf!("nf-fa-xmark");
const NERD_FONT_PLAY: &str = nf!("nf-fa-play");
const NERD_FONT_SPINNER: [&str; 6] = [
    nf!("nf-extra-progress_spinner_1"),
    nf!("nf-extra-progress_spinner_2"),
    nf!("nf-extra-progress_spinner_3"),
    nf!("nf-extra-progress_spinner_4"),
    nf!("nf-extra-progress_spinner_5"),
    nf!("nf-extra-progress_spinner_6"),
];
const HEAVY_BEAD: char = named_char!("BOX DRAWINGS HEAVY HORIZONTAL");
const LIGHT_BEAD: char = named_char!("BOX DRAWINGS LIGHT HORIZONTAL");
const LIGHT_VERTICAL: char = named_char!("BOX DRAWINGS LIGHT VERTICAL");
const HEAVY_LEFT_STUB: char = named_char!("BOX DRAWINGS HEAVY LEFT");
const SQUARE_ROOT: &str = concat!(named_char!("SQUARE ROOT"));
const MULTIPLICATION_SIGN: &str = concat!(named_char!("MULTIPLICATION SIGN"));
const BLACK_SQUARE: &str = concat!(named_char!("BLACK SQUARE"));
const BLACK_RIGHT_TRIANGLE: &str = concat!(named_char!("BLACK RIGHT-POINTING TRIANGLE"));
const ELLIPSIS: &str = concat!(named_char!("HORIZONTAL ELLIPSIS"));
const SUMMATION_MARK: &str = concat!(named_char!("N-ARY SUMMATION"));
const ROUNDED_RULE_CORNER: &str = concat!(
    named_char!("BOX DRAWINGS LIGHT ARC DOWN AND RIGHT"),
    named_char!("BOX DRAWINGS LIGHT HORIZONTAL")
);
const PLAIN_SPINNER: [&str; 4] = ["|", "/", "-", r"\"];
const HEAVY_PROGRESS_TIP: [char; 8] = [
    HEAVY_LEFT_STUB,
    HEAVY_LEFT_STUB,
    HEAVY_LEFT_STUB,
    HEAVY_LEFT_STUB,
    HEAVY_LEFT_STUB,
    HEAVY_LEFT_STUB,
    HEAVY_LEFT_STUB,
    HEAVY_BEAD,
];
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
    vertical_left: line::VERTICAL,
    vertical_right: line::VERTICAL,
    horizontal_top: line::HORIZONTAL,
    horizontal_bottom: line::HORIZONTAL,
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
    failed: NERD_FONT_XMARK,
    bead: HEAVY_BEAD,
    waiting_bead: LIGHT_BEAD,
    growing_tip: GrowingTip::Eighths(HEAVY_PROGRESS_TIP),
    running_mark: NERD_FONT_PLAY,
    root_switch_mark: LIGHT_VERTICAL,
    stage_current: nf!("nf-fa-circle"),
    stage_upcoming: nf!("nf-fa-circle_o"),
    ellipsis: ELLIPSIS,
    chain_link: line::HORIZONTAL,
    separator: nf!("nf-pl-left_soft_divider"),
    spinner: &NERD_FONT_SPINNER,
    icons: NerdIcons::Covered,
    tree: &line::ROUNDED,
    frame: &border::ROUNDED,
    unit_markers: UnitMarkers::Bare {
        waiting: nf!("nf-fa-pause"),
    },
    rule_corner: ROUNDED_RULE_CORNER,
    powerline_arrow: PowerlineArrow::Covered(nf!("nf-pl-left_hard_divider")),
    sum_mark: SUMMATION_MARK,
    stage_done_mark: NERD_FONT_CHECK,
};

pub(super) const UNICODE_GLYPHS: Glyphs = Glyphs {
    tier: GlyphTier::Unicode,
    done: SQUARE_ROOT,
    failed: MULTIPLICATION_SIGN,
    bead: HEAVY_BEAD,
    waiting_bead: LIGHT_BEAD,
    growing_tip: GrowingTip::Eighths(HEAVY_PROGRESS_TIP),
    running_mark: concat!(named_char!("RIGHTWARDS ARROW")),
    root_switch_mark: LIGHT_VERTICAL,
    stage_current: concat!(named_char!("BLACK CIRCLE")),
    stage_upcoming: concat!(named_char!("WHITE CIRCLE")),
    ellipsis: ELLIPSIS,
    chain_link: line::HORIZONTAL,
    separator: line::VERTICAL,
    spinner: &PLAIN_SPINNER,
    icons: NerdIcons::Missing,
    tree: &line::ROUNDED,
    frame: &border::ROUNDED,
    unit_markers: UnitMarkers::Bracketed,
    rule_corner: ROUNDED_RULE_CORNER,
    powerline_arrow: PowerlineArrow::Missing,
    sum_mark: SUMMATION_MARK,
    stage_done_mark: SQUARE_ROOT,
};

pub(super) const CODE_PAGE_GLYPHS: Glyphs = Glyphs {
    tier: GlyphTier::CodePage,
    done: "+",
    failed: "x",
    bead: named_char!("BLACK SQUARE"),
    waiting_bead: named_char!("MIDDLE DOT"),
    growing_tip: GrowingTip::Arrow(named_char!("BLACK RIGHT-POINTING TRIANGLE")),
    running_mark: BLACK_RIGHT_TRIANGLE,
    root_switch_mark: LIGHT_VERTICAL,
    stage_current: BLACK_SQUARE,
    stage_upcoming: concat!(named_char!("MIDDLE DOT")),
    ellipsis: "...",
    chain_link: line::HORIZONTAL,
    separator: line::VERTICAL,
    spinner: &PLAIN_SPINNER,
    icons: NerdIcons::Missing,
    tree: &line::NORMAL,
    frame: &CODE_PAGE_FRAME,
    unit_markers: UnitMarkers::Bracketed,
    rule_corner: line::HORIZONTAL,
    powerline_arrow: PowerlineArrow::Missing,
    sum_mark: "",
    stage_done_mark: BLACK_SQUARE,
};

pub(super) const ASCII_GLYPHS: Glyphs = Glyphs {
    tier: GlyphTier::Ascii,
    done: "+",
    failed: "x",
    bead: '#',
    waiting_bead: '.',
    growing_tip: GrowingTip::Arrow('>'),
    running_mark: ">",
    root_switch_mark: '|',
    stage_current: "*",
    stage_upcoming: "o",
    ellipsis: "...",
    chain_link: "-",
    separator: "|",
    spinner: &PLAIN_SPINNER,
    icons: NerdIcons::Missing,
    tree: &ASCII_TREE_LINES,
    frame: &ASCII_FRAME,
    unit_markers: UnitMarkers::Bracketed,
    rule_corner: "-",
    powerline_arrow: PowerlineArrow::Missing,
    sum_mark: "",
    stage_done_mark: "#",
};
