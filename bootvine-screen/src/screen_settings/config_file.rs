use std::{str::FromStr, time::Duration};

use jiff::fmt::serde::unsigned_duration::friendly::compact::required as friendly_duration;
use serde::{Deserialize, Serialize};
use toml::de::Error as ParseError;

use crate::screen_settings::color_scheme::Colors;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Config {
    pub colors: Colors,
    pub timing: Timing,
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
        toml::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui_core::style::Color;

    fn printed_defaults() -> String {
        toml::to_string_pretty(&Config::default()).expect("printable defaults")
    }

    fn parsed_config(text: &str) -> Config {
        text.parse().expect("valid config")
    }

    #[test]
    fn timing_reads_friendly_durations_and_keeps_unset_defaults() {
        let config = parsed_config("[timing]\nkeep-finished-units-for = \"500ms\"\n");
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
            .parse::<Config>()
            .expect_err("a duration that is not one");
    }

    #[test]
    fn unknown_keys_and_non_slots_are_rejected() {
        [
            "[colors.tree]\nbogus = 3\n",
            "[colors.tree]\nfailed-unit = 16\n",
            "[colors.tree]\nfailed-unit = \"red\"\n",
            "[colors.tree]\nfailed-unit = \"#ff0000\"\n",
            "[palette]\nrunning = \"base09\"\n",
            "[console-palette]\nrunning = \"yellow\"\n",
            "[theme]\nbase08 = \"#ff0000\"\n",
        ]
        .iter()
        .for_each(|text| {
            text.parse::<Config>().expect_err(text);
        });
    }

    #[test]
    fn printed_defaults_read_back_unchanged() {
        let printed = printed_defaults();
        assert!(printed.contains("failed-unit = 9"), "{printed}");
        assert!(printed.contains("finished-unit = 8"), "{printed}");
        assert_eq!(parsed_config(&printed), Config::default());
    }

    #[test]
    fn part_keys_take_slot_numbers_and_keep_unset_defaults() {
        let config = parsed_config("[colors.tree]\nfailed-unit = 13\nrunning-marker = 0\n");
        assert_eq!(config.colors.tree.failed_unit, Color::LightMagenta);
        assert_eq!(config.colors.tree.running_marker, Color::Black);
        assert_eq!(config.colors.tree.target, Color::Cyan);
    }
}
