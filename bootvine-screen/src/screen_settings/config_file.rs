use std::{str::FromStr, time::Duration};

use heck::ToKebabCase;
use jiff::fmt::serde::unsigned_duration::friendly::compact::required as friendly_duration;
use serde::{Deserialize, Serialize};
use toml::{Table, Value, de::Error as ParseError, ser::Error as SerializeError};

use crate::screen_settings::color_scheme::{ColorChoice, Colors};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub colors: ColorChoice,
    pub timing: Timing,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            colors: ColorChoice::Automatic,
            timing: Timing::default(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct ConfigFile {
    colors: Option<Colors>,
    timing: Timing,
}

impl From<ConfigFile> for Config {
    fn from(file: ConfigFile) -> Self {
        Self {
            colors: file.colors.map_or(ColorChoice::Automatic, |colors| {
                ColorChoice::Configured(Box::new(colors))
            }),
            timing: file.timing,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
struct PrintedDefaults {
    colors: Colors,
    timing: Timing,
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

impl FromStr for Config {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        toml::from_str::<ConfigFile>(text).map(Self::from)
    }
}

pub fn default_config_table() -> Result<Table, SerializeError> {
    Table::try_from(PrintedDefaults {
        colors: Colors::default(),
        timing: Timing::default(),
    })
    .map(kebab_color_names)
}

fn kebab_color_names(table: Table) -> Table {
    table
        .into_iter()
        .map(|(key, value)| {
            let value = match value {
                Value::Table(nested) => Value::Table(kebab_color_names(nested)),
                Value::String(name) if name.starts_with(char::is_alphabetic) => {
                    Value::String(name.to_kebab_case())
                }
                other => other,
            };
            (key, value)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ratatui_core::style::Color;

    use super::*;
    use crate::boot_view::console_palette::ConsolePalette;

    fn printed_defaults() -> String {
        toml::to_string_pretty(&default_config_table().expect("serializable defaults"))
            .expect("printable defaults")
    }

    #[test]
    fn timing_reads_friendly_durations_and_keeps_unset_defaults() {
        let config: Config = "[timing]\nkeep-finished-units-for = \"500ms\"\n"
            .parse()
            .expect("valid config");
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
        assert!(
            "[timing]\nkeep-final-frame-for = \"soon\"\n"
                .parse::<Config>()
                .is_err()
        );
    }

    #[test]
    fn unknown_color_keys_are_rejected() {
        assert!(
            "[colors.tree]\nbogus = \"red\"\n"
                .parse::<Config>()
                .is_err()
        );
    }

    #[test]
    fn printed_defaults_read_back_unchanged() {
        let printed = printed_defaults();
        assert!(printed.contains("failed-unit = \"light-red\""), "{printed}");
        assert_eq!(
            printed.parse::<Config>().expect("valid defaults").colors,
            ColorChoice::Configured(Box::default())
        );
    }

    #[test]
    fn a_config_without_colors_lets_the_terminal_pick_them() {
        let config: Config = "[timing]\nkeep-final-frame-for = \"2s\"\n"
            .parse()
            .expect("valid config");
        assert_eq!(config.colors, ColorChoice::Automatic);
        let partial: Config = "[colors.tree]\nfailed-unit = \"red\"\n"
            .parse()
            .expect("valid config");
        assert_eq!(
            partial
                .colors
                .resolved(ConsolePalette::TrueColorTerminal)
                .tree
                .failed_unit,
            Color::Red
        );
    }
}
