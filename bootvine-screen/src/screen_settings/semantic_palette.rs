use ratatui_core::style::Color;
use serde::{Deserialize, Serialize};

use crate::screen_settings::base16_scheme::Base16Slot;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SemanticColor {
    Background,
    Emphasis,
    Muted,
    Dim,
    Line,
    Running,
    Done,
    Failed,
    Waiting,
    Info,
    Accent,
    Highlight,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    default,
    deny_unknown_fields,
    rename_all = "kebab-case",
    bound(deserialize = "SlotValue: Deserialize<'de>, SemanticPalette<SlotValue>: Default")
)]
pub struct SemanticPalette<SlotValue> {
    pub background: SlotValue,
    pub emphasis: SlotValue,
    pub muted: SlotValue,
    pub dim: SlotValue,
    pub line: SlotValue,
    pub running: SlotValue,
    pub done: SlotValue,
    pub failed: SlotValue,
    pub waiting: SlotValue,
    pub info: SlotValue,
    pub accent: SlotValue,
    pub highlight: SlotValue,
}

impl<SlotValue: Copy> SemanticPalette<SlotValue> {
    #[must_use]
    pub fn role_value(&self, name: SemanticColor) -> SlotValue {
        match name {
            SemanticColor::Background => self.background,
            SemanticColor::Emphasis => self.emphasis,
            SemanticColor::Muted => self.muted,
            SemanticColor::Dim => self.dim,
            SemanticColor::Line => self.line,
            SemanticColor::Running => self.running,
            SemanticColor::Done => self.done,
            SemanticColor::Failed => self.failed,
            SemanticColor::Waiting => self.waiting,
            SemanticColor::Info => self.info,
            SemanticColor::Accent => self.accent,
            SemanticColor::Highlight => self.highlight,
        }
    }
}

impl Default for SemanticPalette<Base16Slot> {
    fn default() -> Self {
        Self {
            background: Base16Slot::Base00,
            emphasis: Base16Slot::Base05,
            muted: Base16Slot::Base04,
            dim: Base16Slot::Base03,
            line: Base16Slot::Base02,
            running: Base16Slot::Base09,
            done: Base16Slot::Base0B,
            failed: Base16Slot::Base08,
            waiting: Base16Slot::Base0D,
            info: Base16Slot::Base0D,
            accent: Base16Slot::Base0C,
            highlight: Base16Slot::Base0E,
        }
    }
}

impl Default for SemanticPalette<Color> {
    fn default() -> Self {
        Self {
            background: Color::Black,
            emphasis: Color::White,
            muted: Color::Gray,
            dim: Color::DarkGray,
            line: Color::DarkGray,
            running: Color::Yellow,
            done: Color::Green,
            failed: Color::LightRed,
            waiting: Color::Gray,
            info: Color::Gray,
            accent: Color::Cyan,
            highlight: Color::Yellow,
        }
    }
}
