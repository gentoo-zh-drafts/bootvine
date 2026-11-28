use std::ops::RangeInclusive;

use ratatui_core::symbols::block;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyphs {
    pub done: char,
    pub failed: char,
    pub bead: char,
    pub waiting_bead: char,
    pub still_going: char,
    pub growing_tip: Option<[char; 8]>,
    pub running_mark: char,
    pub root_switch_mark: char,
    pub stage_current: char,
    pub stage_upcoming: char,
    pub ellipsis: &'static str,
    pub chain_link: &'static str,
}

const NERD_FONT_CHECK: char = '\u{f00c}';
const NERD_FONT_TIMES: char = '\u{f00d}';
const NERD_FONT_PLAY: char = '\u{f04b}';
const NERD_FONT_CIRCLES: &str = "\u{f111}\u{f10c}";

const DONE: [char; 3] = [NERD_FONT_CHECK, '√', '+'];
const FAILED: [char; 3] = [NERD_FONT_TIMES, '×', 'x'];
const BEAD: [char; 2] = ['■', '#'];
const WAITING_BEAD: [char; 2] = ['·', '.'];
const STILL_GOING: [char; 3] = [NERD_FONT_PLAY, '▶', '>'];
const RUNNING_MARK: [char; 4] = [NERD_FONT_PLAY, '►', '▶', '>'];
const ROOT_SWITCH_MARK: [char; 2] = ['│', '|'];
const STAGE_MARKS: [&str; 5] = [NERD_FONT_CIRCLES, "◆◇", "●○", "◆○", "*o"];
const PRIVATE_USE_AREAS: [RangeInclusive<char>; 3] = [
    '\u{e000}'..='\u{f8ff}',
    '\u{f0000}'..='\u{ffffd}',
    '\u{100000}'..='\u{10fffd}',
];
const ELLIPSIS: [&str; 2] = ["…", "..."];
const CHAIN_LINK: [&str; 2] = ["─", "-"];

fn first_character(symbol: &str) -> char {
    symbol
        .chars()
        .next()
        .expect("every block symbol has a character")
}

fn growing_tip_from(block_set: &block::Set) -> [char; 8] {
    [
        block_set.one_eighth,
        block_set.one_quarter,
        block_set.three_eighths,
        block_set.half,
        block_set.five_eighths,
        block_set.three_quarters,
        block_set.seven_eighths,
        block_set.full,
    ]
    .map(|eighths| {
        if eighths.trim().is_empty() {
            block_set.half
        } else {
            eighths
        }
    })
    .map(first_character)
}

fn outside_private_use(symbol: char) -> bool {
    !PRIVATE_USE_AREAS
        .iter()
        .any(|private_area| private_area.contains(&symbol))
}

impl Default for Glyphs {
    fn default() -> Self {
        Self::fitting(outside_private_use)
    }
}

impl Glyphs {
    pub fn fitting(covers: impl Fn(char) -> bool) -> Self {
        let symbol = |candidates: &[char]| {
            candidates
                .iter()
                .copied()
                .find(|candidate| covers(*candidate))
                .unwrap_or(candidates[candidates.len() - 1])
        };
        let text = |candidates: &[&'static str]| {
            candidates
                .iter()
                .copied()
                .find(|candidate| candidate.chars().all(&covers))
                .unwrap_or(candidates[candidates.len() - 1])
        };
        let stage_marks: Vec<char> = text(&STAGE_MARKS).chars().collect();
        Self {
            done: symbol(&DONE),
            failed: symbol(&FAILED),
            bead: symbol(&BEAD),
            waiting_bead: symbol(&WAITING_BEAD),
            still_going: symbol(&STILL_GOING),
            growing_tip: [block::NINE_LEVELS, block::THREE_LEVELS]
                .iter()
                .map(growing_tip_from)
                .find(|tip| tip.iter().all(|eighth| covers(*eighth))),
            running_mark: symbol(&RUNNING_MARK),
            root_switch_mark: symbol(&ROOT_SWITCH_MARK),
            stage_current: stage_marks[0],
            stage_upcoming: stage_marks[1],
            ellipsis: text(&ELLIPSIS),
            chain_link: text(&CHAIN_LINK),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAT2_TERMINUS16: &str = "×■●▶·•…│├└─━█▒░↑↓←→≥";
    const TER_U32N: &str =
        "•‼←↑→↓↔↕↨√∟≈≤≥⌂⌠⌡─│┌┐└┘├┤┬┴┼═║╒╔╗╘╙╚╛╝╞╟╠╡╣╦╧╨╩╪╬▀▄█▌▐░▒▓■▬▲▶►▼◀◄◆○◘◙☺☻☼♀♂♠♣♥♦♪♫♬·";
    const DEFAULT8X16: &str = "√■○►▶·•│├└─▌▐█▓▒░▀▄↑↓←→≥";

    fn covered_by(font: &'static str) -> impl Fn(char) -> bool {
        move |symbol| symbol.is_ascii() || font.contains(symbol)
    }

    #[test]
    fn a_font_without_the_square_root_and_pointer_falls_back() {
        let glyphs = Glyphs::fitting(covered_by(LAT2_TERMINUS16));
        assert_eq!(glyphs.done, '+');
        assert_eq!(glyphs.running_mark, '▶');
        assert_eq!(glyphs.failed, '×');
        assert_eq!(glyphs.ellipsis, "…");
        assert_eq!((glyphs.stage_current, glyphs.stage_upcoming), ('*', 'o'));
    }

    #[test]
    fn the_built_in_kernel_font_loses_the_cross_and_ellipsis() {
        let glyphs = Glyphs::fitting(covered_by(DEFAULT8X16));
        assert_eq!(glyphs.done, '√');
        assert_eq!(glyphs.failed, 'x');
        assert_eq!(glyphs.ellipsis, "...");
        assert_eq!(glyphs.chain_link, "─");
        assert_eq!((glyphs.stage_current, glyphs.stage_upcoming), ('*', 'o'));
        assert_eq!(
            glyphs.growing_tip,
            Some(['▌', '▌', '▌', '▌', '▌', '▌', '█', '█'])
        );
    }

    #[test]
    fn terminus_codepage_font_keeps_diamond_stages_and_a_coarse_tip() {
        let glyphs = Glyphs::fitting(covered_by(TER_U32N));
        assert_eq!((glyphs.stage_current, glyphs.stage_upcoming), ('◆', '○'));
        assert_eq!(glyphs.done, '√');
        assert_eq!(glyphs.failed, 'x');
        assert_eq!(
            glyphs.growing_tip,
            Some(['▌', '▌', '▌', '▌', '▌', '▌', '█', '█'])
        );
    }

    #[test]
    fn a_nerd_font_gets_its_icons_for_the_marks() {
        let glyphs = Glyphs::fitting(|_| true);
        assert_eq!(
            (glyphs.done, glyphs.failed, glyphs.running_mark),
            (NERD_FONT_CHECK, NERD_FONT_TIMES, NERD_FONT_PLAY)
        );
        assert_eq!(
            (glyphs.stage_current, glyphs.stage_upcoming),
            ('\u{f111}', '\u{f10c}')
        );
        assert_eq!(glyphs.bead, '■');
    }

    #[test]
    fn a_text_font_without_geometric_shapes_falls_back_to_ascii_marks() {
        let glyphs = Glyphs::fitting(covered_by("√×…│├└─█▏▎▍▌▋▊▉"));
        assert_eq!((glyphs.done, glyphs.failed), ('√', '×'));
        assert_eq!((glyphs.stage_current, glyphs.stage_upcoming), ('*', 'o'));
        assert_eq!((glyphs.running_mark, glyphs.bead), ('>', '#'));
    }

    #[test]
    fn full_unicode_keeps_every_preferred_glyph() {
        let glyphs = Glyphs::default();
        assert_eq!((glyphs.done, glyphs.running_mark), ('√', '►'));
        assert_eq!(
            glyphs.growing_tip,
            Some(['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'])
        );
    }
}
