use ratatui_core::style::Color;
use serde::{Deserialize, Serialize};

use crate::boot_view::console_palette::ConsolePalette;

const NIGHT_BACKGROUND: Color = Color::Rgb(0x1a, 0x1b, 0x26);
const NIGHT_FOREGROUND: Color = Color::Rgb(0xc0, 0xca, 0xf5);
const NIGHT_SOFT_FOREGROUND: Color = Color::Rgb(0xa9, 0xb1, 0xd6);
const NIGHT_COMMENT: Color = Color::Rgb(0x56, 0x5f, 0x89);
const NIGHT_LINE: Color = Color::Rgb(0x41, 0x48, 0x68);
const NIGHT_BLUE: Color = Color::Rgb(0x7a, 0xa2, 0xf7);
const NIGHT_CYAN: Color = Color::Rgb(0x7d, 0xcf, 0xff);
const NIGHT_PURPLE: Color = Color::Rgb(0xbb, 0x9a, 0xf7);
const NIGHT_GREEN: Color = Color::Rgb(0x9e, 0xce, 0x6a);
const NIGHT_ORANGE: Color = Color::Rgb(0xff, 0x9e, 0x64);
const NIGHT_RED: Color = Color::Rgb(0xf7, 0x76, 0x8e);
const NIGHT_TEAL: Color = Color::Rgb(0x73, 0xda, 0xca);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorChoice {
    Configured(Box<Colors>),
    Automatic,
}

impl ColorChoice {
    #[must_use]
    pub fn resolved(&self, palette: ConsolePalette) -> Colors {
        match (self, palette) {
            (Self::Configured(colors), _) => **colors,
            (Self::Automatic, ConsolePalette::TrueColorTerminal) => Colors::tokyo_night(),
            (
                Self::Automatic,
                ConsolePalette::Terminal
                | ConsolePalette::SixteenColorVt
                | ConsolePalette::EightColorVt,
            ) => Colors::default(),
        }
    }
}

impl Colors {
    #[must_use]
    pub fn tokyo_night() -> Self {
        Self {
            header: HeaderColors {
                origin: NIGHT_FOREGROUND,
                separators: NIGHT_COMMENT,
                total_time: NIGHT_FOREGROUND,
                segment_text: NIGHT_BACKGROUND,
                host_background: NIGHT_BLUE,
                system_background: NIGHT_PURPLE,
                generation_background: NIGHT_CYAN,
                kernel_background: NIGHT_TEAL,
            },
            stages: StageColors {
                branches: NIGHT_COMMENT,
                finished_label: NIGHT_SOFT_FOREGROUND,
                finished_time: NIGHT_GREEN,
                unit_count: NIGHT_COMMENT,
                failed_count: NIGHT_RED,
                current: NIGHT_PURPLE,
            },
            tree: TreeColors {
                branches: NIGHT_COMMENT,
                columns: NIGHT_COMMENT,
                target: NIGHT_CYAN,
                current_stage: NIGHT_PURPLE,
                reached_stage: NIGHT_GREEN,
                running_unit: NIGHT_FOREGROUND,
                running_marker: NIGHT_ORANGE,
                waiting_unit: NIGHT_SOFT_FOREGROUND,
                waiting_marker: NIGHT_BLUE,
                finished_unit: NIGHT_COMMENT,
                finished_marker: NIGHT_GREEN,
                failed_unit: NIGHT_RED,
                overflow: NIGHT_COMMENT,
            },
            timeline: TimelineColors {
                rule: NIGHT_LINE,
                title: NIGHT_BLUE,
                axis: NIGHT_COMMENT,
                milestone: NIGHT_TEAL,
                finished: NIGHT_GREEN,
                finished_label: NIGHT_SOFT_FOREGROUND,
                failed: NIGHT_RED,
                queued_bar: NIGHT_COMMENT,
                running: NIGHT_ORANGE,
                running_label: NIGHT_FOREGROUND,
            },
            failures: FailureColors {
                rule: NIGHT_LINE,
                title: NIGHT_RED,
                unit: NIGHT_RED,
                reason: NIGHT_FOREGROUND,
                log: NIGHT_SOFT_FOREGROUND,
                overflow: NIGHT_COMMENT,
            },
            footer: FooterColors {
                rule: NIGHT_LINE,
                done: NIGHT_GREEN,
                running: NIGHT_ORANGE,
                waiting: NIGHT_BLUE,
                failed: NIGHT_RED,
                no_failures: NIGHT_COMMENT,
            },
            password: PasswordColors {
                frame: NIGHT_PURPLE,
                message: NIGHT_FOREGROUND,
                hint: NIGHT_COMMENT,
                checking: NIGHT_SOFT_FOREGROUND,
                rejected: NIGHT_RED,
                backdrop: NIGHT_LINE,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Colors {
    pub header: HeaderColors,
    pub stages: StageColors,
    pub tree: TreeColors,
    pub timeline: TimelineColors,
    pub failures: FailureColors,
    pub footer: FooterColors,
    pub password: PasswordColors,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct HeaderColors {
    pub origin: Color,
    pub separators: Color,
    pub total_time: Color,
    pub segment_text: Color,
    pub host_background: Color,
    pub system_background: Color,
    pub generation_background: Color,
    pub kernel_background: Color,
}

impl Default for HeaderColors {
    fn default() -> Self {
        Self {
            origin: Color::White,
            separators: Color::DarkGray,
            total_time: Color::White,
            segment_text: Color::Reset,
            host_background: Color::Reset,
            system_background: Color::Reset,
            generation_background: Color::Reset,
            kernel_background: Color::Reset,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct StageColors {
    pub branches: Color,
    pub finished_label: Color,
    pub finished_time: Color,
    pub unit_count: Color,
    pub failed_count: Color,
    pub current: Color,
}

impl Default for StageColors {
    fn default() -> Self {
        Self {
            branches: Color::DarkGray,
            finished_label: Color::Gray,
            finished_time: Color::Green,
            unit_count: Color::Gray,
            failed_count: Color::LightRed,
            current: Color::White,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct TreeColors {
    pub branches: Color,
    pub columns: Color,
    pub target: Color,
    pub current_stage: Color,
    pub reached_stage: Color,
    pub running_unit: Color,
    pub running_marker: Color,
    pub waiting_unit: Color,
    pub waiting_marker: Color,
    pub finished_unit: Color,
    pub finished_marker: Color,
    pub failed_unit: Color,
    pub overflow: Color,
}

impl Default for TreeColors {
    fn default() -> Self {
        Self {
            branches: Color::DarkGray,
            columns: Color::DarkGray,
            target: Color::Cyan,
            current_stage: Color::Yellow,
            reached_stage: Color::Green,
            running_unit: Color::White,
            running_marker: Color::Yellow,
            waiting_unit: Color::Gray,
            waiting_marker: Color::Gray,
            finished_unit: Color::DarkGray,
            finished_marker: Color::Green,
            failed_unit: Color::LightRed,
            overflow: Color::Gray,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct TimelineColors {
    pub rule: Color,
    pub title: Color,
    pub axis: Color,
    pub milestone: Color,
    pub finished: Color,
    pub finished_label: Color,
    pub failed: Color,
    pub queued_bar: Color,
    pub running: Color,
    pub running_label: Color,
}

impl Default for TimelineColors {
    fn default() -> Self {
        Self {
            rule: Color::DarkGray,
            title: Color::Gray,
            axis: Color::DarkGray,
            milestone: Color::Green,
            finished: Color::Green,
            finished_label: Color::Gray,
            failed: Color::LightRed,
            queued_bar: Color::Gray,
            running: Color::Yellow,
            running_label: Color::White,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct FailureColors {
    pub rule: Color,
    pub title: Color,
    pub unit: Color,
    pub reason: Color,
    pub log: Color,
    pub overflow: Color,
}

impl Default for FailureColors {
    fn default() -> Self {
        Self {
            rule: Color::DarkGray,
            title: Color::LightRed,
            unit: Color::LightRed,
            reason: Color::White,
            log: Color::Gray,
            overflow: Color::DarkGray,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct FooterColors {
    pub rule: Color,
    pub done: Color,
    pub running: Color,
    pub waiting: Color,
    pub failed: Color,
    pub no_failures: Color,
}

impl Default for FooterColors {
    fn default() -> Self {
        Self {
            rule: Color::DarkGray,
            done: Color::Green,
            running: Color::Yellow,
            waiting: Color::Gray,
            failed: Color::LightRed,
            no_failures: Color::Gray,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct PasswordColors {
    pub frame: Color,
    pub message: Color,
    pub hint: Color,
    pub checking: Color,
    pub rejected: Color,
    pub backdrop: Color,
}

impl Default for PasswordColors {
    fn default() -> Self {
        Self {
            frame: Color::Yellow,
            message: Color::White,
            hint: Color::DarkGray,
            checking: Color::Gray,
            rejected: Color::LightRed,
            backdrop: Color::DarkGray,
        }
    }
}
