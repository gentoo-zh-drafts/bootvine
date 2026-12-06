use std::{mem::take, str::FromStr, time::Duration};

use heck::ToKebabCase;
use jiff::fmt::serde::unsigned_duration::friendly::compact::required as friendly_duration;
use ratatui_core::style::Color;
use serde::{Deserialize, Serialize};
use toml::{Table, Value, de::Error as ParseError, ser::Error as SerializeError};

use crate::screen_settings::{
    base16_scheme::{Base16Scheme, Base16Slot, ThemeSettings},
    color_scheme::{ColorSettings, Colors},
    semantic_palette::{SemanticColor, SemanticPalette},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub colors: ColorSettings,
    pub timing: Timing,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct ConfigFile {
    pub colors: Colors<SemanticColor>,
    pub palette: SemanticPalette<Base16Slot>,
    pub console_palette: SemanticPalette<Color>,
    pub theme: ThemeSettings,
    pub timing: Timing,
}

impl ConfigFile {
    #[must_use]
    pub fn into_config(self, theme_scheme: Base16Scheme) -> Config {
        Config {
            colors: ColorSettings {
                roles: self.colors,
                palette: self.palette,
                console_palette: self.console_palette,
                theme: theme_scheme.with_slot_overrides(&self.theme.slot_overrides),
            },
            timing: self.timing,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Timing {
    #[serde(with = "friendly_duration")]
    pub keep_finished_units_for: Duration,
    #[serde(with = "friendly_duration")]
    pub hide_runs_shorter_than: Duration,
    #[serde(with = "friendly_duration")]
    pub keep_final_frame_for: Duration,
    #[serde(with = "friendly_duration")]
    pub wait_for_display_manager: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            keep_finished_units_for: Duration::from_secs(2),
            hide_runs_shorter_than: Duration::from_secs(1),
            keep_final_frame_for: Duration::from_secs(1),
            wait_for_display_manager: Duration::from_secs(10),
        }
    }
}

impl FromStr for ConfigFile {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        toml::from_str(text)
    }
}

pub fn default_config_table() -> Result<Table, SerializeError> {
    let mut table = Table::try_from(ConfigFile {
        theme: ThemeSettings::printed_default(),
        ..ConfigFile::default()
    })?;
    if let Some(Value::Table(console_palette)) = table.get_mut("console-palette") {
        *console_palette = kebab_color_names(take(console_palette));
    }
    Ok(table)
}

fn kebab_color_names(mut table: Table) -> Table {
    table.iter_mut().for_each(|(_, value)| {
        if let Value::String(name) = value
            && name.starts_with(char::is_alphabetic)
        {
            *name = name.to_kebab_case();
        }
    });
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_view::console_palette::ConsolePalette;

    fn printed_defaults() -> String {
        toml::to_string_pretty(&default_config_table().expect("serializable defaults"))
            .expect("printable defaults")
    }

    fn builtin_config(text: &str) -> Config {
        text.parse::<ConfigFile>()
            .expect("valid config")
            .into_config(Base16Scheme::default())
    }

    #[test]
    fn timing_reads_friendly_durations_and_keeps_unset_defaults() {
        let config = builtin_config("[timing]\nkeep-finished-units-for = \"500ms\"\n");
        assert_eq!(
            config.timing.keep_finished_units_for,
            Duration::from_millis(500)
        );
        assert_eq!(
            config.timing.keep_final_frame_for,
            Timing::default().keep_final_frame_for
        );
    }

    #[test]
    fn nonsense_durations_are_rejected() {
        "[timing]\nkeep-final-frame-for = \"soon\"\n"
            .parse::<ConfigFile>()
            .expect_err("a duration that is not one");
    }

    #[test]
    fn unknown_keys_are_rejected() {
        [
            "[colors.tree]\nbogus = \"dim\"\n",
            "[colors.tree]\nfailed-unit = \"yellow\"\n",
            "[palette]\nbogus = \"base00\"\n",
            "[palette]\nrunning = \"base10\"\n",
            "[theme]\nbase10 = \"#000000\"\n",
            "[theme]\nbase08 = \"red\"\n",
        ]
        .iter()
        .for_each(|text| {
            text.parse::<ConfigFile>().expect_err(text);
        });
    }

    #[test]
    fn printed_defaults_read_back_unchanged() {
        let printed = printed_defaults();
        assert!(printed.contains("failed-unit = \"failed\""), "{printed}");
        assert!(printed.contains("failed = \"light-red\""), "{printed}");
        assert!(printed.contains("base0A = \"#"), "{printed}");
        assert_eq!(builtin_config(&printed), Config::default());
    }

    #[test]
    fn role_keys_take_semantic_names_and_theme_slots_override() {
        let config = builtin_config(
            "[colors.tree]\nfailed-unit = \"highlight\"\n[theme]\nbase0E = \"ff0000\"\n",
        );
        assert_eq!(
            config
                .colors
                .resolved(ConsolePalette::TrueColorTerminal)
                .tree
                .failed_unit,
            Color::Rgb(255, 0, 0)
        );
        assert_eq!(
            config
                .colors
                .resolved(ConsolePalette::SixteenColorVt)
                .tree
                .failed_unit,
            Color::Yellow
        );
    }
}
