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
        Self::fitting(|symbol| {
            !PRIVATE_USE_AREAS
                .iter()
                .any(|private_area| private_area.contains(&symbol))
        })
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
                    .find(|tip| tip.iter().copied().all(&covers))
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
            spinner: if NERD_FONT_SPINNER.iter().copied().all(&covers) {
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
