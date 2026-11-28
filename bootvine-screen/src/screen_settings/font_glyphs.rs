use std::ops::RangeInclusive;

use ratatui_core::symbols::{block, line};

use crate::boot_model::{UnitKind, boot_origin::OriginRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyphs {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeConnectors {
    pub branch: String,
    pub last_branch: String,
    pub passing_trunk: String,
}

impl From<&line::Set<'_>> for TreeConnectors {
    fn from(line_set: &line::Set<'_>) -> Self {
        Self {
            branch: format!("{}{} ", line_set.vertical_right, line_set.horizontal),
            last_branch: format!("{}{} ", line_set.bottom_left, line_set.horizontal),
            passing_trunk: format!("{}  ", line_set.vertical),
        }
    }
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

struct ProgressBars {
    bead: char,
    waiting_bead: char,
    growing_tip: GrowingTip,
    stage_done_mark: char,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NerdIcons {
    Covered,
    Missing,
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
const SEPARATOR: [&str; 3] = [" \u{e0b1} ", " │ ", " | "];
const NERD_FONT_SPINNER: [char; 6] = [
    '\u{ee06}', '\u{ee07}', '\u{ee08}', '\u{ee09}', '\u{ee0a}', '\u{ee0b}',
];
const PLAIN_SPINNER: [char; 4] = ['|', '/', '-', '\\'];
const HEAVY_PROGRESS_TIP: [char; 8] = ['╸', '╸', '╸', '╸', '╸', '╸', '╸', '━'];
const HEAVY_PROGRESS_LINES: [char; 2] = ['━', '─'];
const BARE_WAITING_MARKS: [char; 2] = ['\u{f04c}', '⏸'];
const RULE_CORNER: [&str; 2] = ["╭─", "─"];
const POWERLINE_ARROW: char = '\u{e0b0}';
const SUM_MARK: [&str; 2] = ["∑ ", ""];
const ELAPSED_MARK: [&str; 3] = ["\u{f017} ", "⏱ ", ""];

const HOST_ICON: &str = "\u{f108} ";
const NIXOS_ICON: &str = "\u{f313} ";
const LINUX_ICON: &str = "\u{f17c} ";
const GENERATION_ICON: &str = "\u{f417} ";
const KERNEL_ICON: &str = "\u{f31a} ";
const RUNNING_ICON: &str = "\u{f04b} ";
const WAITING_ICON: &str = "\u{f252} ";
const LOCK_ICON: &str = "\u{f023} ";
const SOCKET_ICON: &str = "\u{f1e6} ";
const MOUNT_ICON: &str = "\u{f07b} ";
const AUTOMOUNT_ICON: &str = "\u{f07c} ";
const DEVICE_ICON: &str = "\u{f0a0} ";
const SWAP_ICON: &str = "\u{f04e1} ";
const PATH_ICON: &str = "\u{f15b} ";
const TIMER_ICON: &str = "\u{f017} ";
const SLICE_ICON: &str = "\u{f0e8} ";
const ALL_ICONS: [&str; 16] = [
    HOST_ICON,
    NIXOS_ICON,
    LINUX_ICON,
    GENERATION_ICON,
    KERNEL_ICON,
    RUNNING_ICON,
    WAITING_ICON,
    LOCK_ICON,
    SOCKET_ICON,
    MOUNT_ICON,
    AUTOMOUNT_ICON,
    DEVICE_ICON,
    SWAP_ICON,
    PATH_ICON,
    TIMER_ICON,
    SLICE_ICON,
];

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

impl NerdIcons {
    fn shown(self, icon: &'static str) -> &'static str {
        match self {
            Self::Covered => icon,
            Self::Missing => "",
        }
    }

    #[must_use]
    pub fn origin_icon(self, role: OriginRole, text: &str) -> &'static str {
        self.shown(match role {
            OriginRole::Host => HOST_ICON,
            OriginRole::System if text.starts_with("NixOS") => NIXOS_ICON,
            OriginRole::System => LINUX_ICON,
            OriginRole::Generation => GENERATION_ICON,
            OriginRole::Kernel => KERNEL_ICON,
        })
    }

    #[must_use]
    pub fn running_icon(self) -> &'static str {
        self.shown(RUNNING_ICON)
    }

    #[must_use]
    pub fn waiting_icon(self) -> &'static str {
        self.shown(WAITING_ICON)
    }

    #[must_use]
    pub fn lock_icon(self) -> &'static str {
        self.shown(LOCK_ICON)
    }

    #[must_use]
    pub fn kind_icon(self, kind: UnitKind) -> &'static str {
        self.shown(match kind {
            UnitKind::Service | UnitKind::Target | UnitKind::Other => "",
            UnitKind::Socket => SOCKET_ICON,
            UnitKind::Mount => MOUNT_ICON,
            UnitKind::Automount => AUTOMOUNT_ICON,
            UnitKind::Device => DEVICE_ICON,
            UnitKind::Swap => SWAP_ICON,
            UnitKind::Path => PATH_ICON,
            UnitKind::Timer => TIMER_ICON,
            UnitKind::Slice | UnitKind::Scope => SLICE_ICON,
        })
    }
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
        let progress = if HEAVY_PROGRESS_LINES
            .into_iter()
            .chain(HEAVY_PROGRESS_TIP)
            .all(&covers)
        {
            ProgressBars {
                bead: HEAVY_PROGRESS_LINES[0],
                waiting_bead: HEAVY_PROGRESS_LINES[1],
                growing_tip: GrowingTip::Eighths(HEAVY_PROGRESS_TIP),
                stage_done_mark: symbol(&DONE),
            }
        } else {
            ProgressBars {
                bead: symbol(&BEAD),
                waiting_bead: symbol(&WAITING_BEAD),
                growing_tip: [block::NINE_LEVELS, block::THREE_LEVELS]
                    .iter()
                    .map(growing_tip_from)
                    .find(|tip| tip.iter().all(|eighth| covers(*eighth)))
                    .map_or(GrowingTip::Missing, GrowingTip::Eighths),
                stage_done_mark: symbol(&BEAD),
            }
        };
        let tree_covered = |line_set: &&line::Set| {
            [
                line_set.vertical,
                line_set.horizontal,
                line_set.vertical_right,
                line_set.bottom_left,
            ]
            .iter()
            .all(|symbol| symbol.chars().all(&covers))
        };
        Self {
            done: symbol(&DONE),
            failed: symbol(&FAILED),
            bead: progress.bead,
            waiting_bead: progress.waiting_bead,
            still_going: symbol(&STILL_GOING),
            growing_tip: progress.growing_tip,
            running_mark: symbol(&RUNNING_MARK),
            root_switch_mark: symbol(&ROOT_SWITCH_MARK),
            stage_current: stage_marks[0],
            stage_upcoming: stage_marks[1],
            ellipsis: text(&ELLIPSIS),
            chain_link: text(&CHAIN_LINK),
            separator: text(&SEPARATOR),
            spinner: if NERD_FONT_SPINNER.iter().all(|frame| covers(*frame)) {
                &NERD_FONT_SPINNER
            } else {
                &PLAIN_SPINNER
            },
            icons: if ALL_ICONS.iter().all(|icon| icon.chars().all(&covers)) {
                NerdIcons::Covered
            } else {
                NerdIcons::Missing
            },
            tree: [&line::ROUNDED, &line::THICK]
                .into_iter()
                .find(tree_covered)
                .unwrap_or(&line::NORMAL),
            unit_markers: BARE_WAITING_MARKS
                .iter()
                .copied()
                .find(|waiting| covers(*waiting))
                .map_or(UnitMarkers::Bracketed, |waiting| UnitMarkers::Bare {
                    waiting,
                }),
            rule_corner: text(&RULE_CORNER),
            powerline_arrow: if covers(POWERLINE_ARROW) {
                PowerlineArrow::Covered(POWERLINE_ARROW)
            } else {
                PowerlineArrow::Missing
            },
            sum_mark: text(&SUM_MARK),
            elapsed_mark: text(&ELAPSED_MARK),
            stage_done_mark: progress.stage_done_mark,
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
            GrowingTip::Eighths(['▌', '▌', '▌', '▌', '▌', '▌', '█', '█'])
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
            GrowingTip::Eighths(['▌', '▌', '▌', '▌', '▌', '▌', '█', '█'])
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
        assert_eq!(glyphs.bead, '━');
    }

    #[test]
    fn a_text_font_without_geometric_shapes_falls_back_to_ascii_marks() {
        let glyphs = Glyphs::fitting(covered_by("√×…│├└─█▏▎▍▌▋▊▉"));
        assert_eq!((glyphs.done, glyphs.failed), ('√', '×'));
        assert_eq!((glyphs.stage_current, glyphs.stage_upcoming), ('*', 'o'));
        assert_eq!((glyphs.running_mark, glyphs.bead), ('>', '#'));
    }

    #[test]
    fn a_nerd_font_divides_with_a_chevron_and_spins_its_own_spinner() {
        let glyphs = Glyphs::fitting(|_| true);
        assert_eq!(glyphs.separator, " \u{e0b1} ");
        assert_eq!(glyphs.spinner, NERD_FONT_SPINNER);
        assert_eq!(glyphs.icons, NerdIcons::Covered);
        assert_eq!(glyphs.icons.kind_icon(UnitKind::Socket), SOCKET_ICON);
        assert_eq!(
            glyphs.icons.origin_icon(OriginRole::System, "Fedora 43"),
            LINUX_ICON
        );
    }

    #[test]
    fn console_fonts_divide_with_a_box_line_and_show_no_icons() {
        [DEFAULT8X16, TER_U32N].into_iter().for_each(|font| {
            let glyphs = Glyphs::fitting(covered_by(font));
            assert_eq!(glyphs.separator, " │ ");
            assert_eq!(glyphs.spinner, PLAIN_SPINNER);
            assert_eq!(glyphs.icons.kind_icon(UnitKind::Mount), "");
        });
        assert_eq!(Glyphs::fitting(covered_by("")).separator, " | ");
    }

    #[test]
    fn a_rich_font_gets_rounded_corners_bare_marks_and_progress_bars() {
        let glyphs = Glyphs::fitting(|_| true);
        assert_eq!(glyphs.tree, &line::ROUNDED);
        assert_eq!(
            glyphs.unit_markers,
            UnitMarkers::Bare {
                waiting: '\u{f04c}'
            }
        );
        assert_eq!((glyphs.bead, glyphs.waiting_bead), ('━', '─'));
        assert_eq!(
            glyphs.powerline_arrow,
            PowerlineArrow::Covered(POWERLINE_ARROW)
        );
        assert_eq!((glyphs.rule_corner, glyphs.sum_mark), ("╭─", "∑ "));
        let unicode = Glyphs::default();
        assert_eq!(unicode.unit_markers, UnitMarkers::Bare { waiting: '⏸' });
        assert_eq!(unicode.powerline_arrow, PowerlineArrow::Missing);
        assert_eq!(unicode.elapsed_mark, "⏱ ");
    }

    #[test]
    fn a_font_without_arcs_keeps_heavy_lines() {
        let glyphs = Glyphs::fitting(|symbol| symbol != '╰');
        assert_eq!(glyphs.tree, &line::THICK);
    }

    #[test]
    fn console_fonts_keep_light_lines_brackets_and_beads() {
        [DEFAULT8X16, TER_U32N, LAT2_TERMINUS16]
            .into_iter()
            .for_each(|font| {
                let glyphs = Glyphs::fitting(covered_by(font));
                assert_eq!(glyphs.tree, &line::NORMAL);
                assert_eq!(glyphs.unit_markers, UnitMarkers::Bracketed);
                assert_ne!(glyphs.bead, '━');
                assert_eq!((glyphs.rule_corner, glyphs.sum_mark), ("─", ""));
            });
    }

    #[test]
    fn full_unicode_keeps_every_preferred_glyph() {
        let glyphs = Glyphs::default();
        assert_eq!((glyphs.done, glyphs.running_mark), ('√', '►'));
        assert_eq!(glyphs.growing_tip, GrowingTip::Eighths(HEAVY_PROGRESS_TIP));
    }
}
