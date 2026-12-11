use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bootvine_screen::screen_settings::{
    base16_scheme::{Base16Scheme, SchemeParseError, SchemeSource, ThemeSettings},
    config_file::{Config, ConfigFile},
};
use toml::de::Error as ParseError;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read: {0}")]
    Unreadable(#[from] io::Error),
    #[error("invalid: {0}")]
    Invalid(#[from] ParseError),
    #[error(transparent)]
    Theme(#[from] ThemeError),
}

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("cannot read the theme {}: {source}", path.display())]
    Unreadable { path: PathBuf, source: io::Error },
    #[error("invalid theme {}: {source}", path.display())]
    Invalid {
        path: PathBuf,
        source: Box<SchemeParseError>,
    },
}

pub fn read_config_file(path: &Path) -> Result<ConfigFile, ConfigError> {
    Ok(fs::read_to_string(path)?.parse()?)
}

pub fn read_theme_scheme(theme: &ThemeSettings) -> Result<Base16Scheme, ThemeError> {
    let SchemeSource::SchemeFile(path) = theme.scheme_source() else {
        return Ok(Base16Scheme::default());
    };
    let scheme_yaml = fs::read_to_string(&path).map_err(|source| ThemeError::Unreadable {
        path: path.clone(),
        source,
    })?;
    scheme_yaml.parse().map_err(|source| ThemeError::Invalid {
        path,
        source: Box::new(source),
    })
}

pub fn read_config_with_theme(path: &Path) -> Result<Config, ConfigError> {
    let config_file = read_config_file(path)?;
    let theme_scheme = read_theme_scheme(&config_file.theme)?;
    Ok(config_file.into_config(theme_scheme))
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use bootvine_screen::screen_settings::base16_scheme::Base16Slot;
    use ratatui::style::Color;

    use super::*;

    const SCHEME_WITH_BLUE_BASE0D: &str =
        "palette:\n  base00: \"#000000\"\n  base01: \"#010101\"\n  base02: \"#020202\"\n  base03: \
         \"#030303\"\n  base04: \"#040404\"\n  base05: \"#050505\"\n  base06: \"#060606\"\n  \
         base07: \"#070707\"\n  base08: \"#080808\"\n  base09: \"#090909\"\n  base0A: \
         \"#0a0a0a\"\n  base0B: \"#0b0b0b\"\n  base0C: \"#0c0c0c\"\n  base0D: \"#0000ff\"\n  \
         base0E: \"#0e0e0e\"\n  base0F: \"#0f0f0f\"\n";

    fn scheme_directory(test_name: &str) -> PathBuf {
        let directory = env::temp_dir().join(format!("bootvine-{test_name}-{}", process::id()));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn named_themes_take_overrides_on_top_of_the_scheme_file() {
        let directory = scheme_directory("named-theme");
        fs::write(directory.join("test-scheme.yaml"), SCHEME_WITH_BLUE_BASE0D).unwrap();
        let config_path = directory.join("bootvine.toml");
        fs::write(
            &config_path,
            format!(
                "[theme]\nname = \"test-scheme\"\nscheme-directory = \"{}\"\nbase08 = \
                 \"#ff0000\"\n",
                directory.display()
            ),
        )
        .unwrap();
        let theme = read_config_with_theme(&config_path).unwrap().colors.theme;
        fs::remove_dir_all(&directory).unwrap();
        assert_eq!(
            theme.color_in_slot(Base16Slot::Base08),
            Color::Rgb(255, 0, 0)
        );
        assert_eq!(
            theme.color_in_slot(Base16Slot::Base0D),
            Color::Rgb(0, 0, 255)
        );
        assert_eq!(theme.color_in_slot(Base16Slot::Base00), Color::Rgb(0, 0, 0));
    }

    #[test]
    fn a_missing_scheme_names_its_path() {
        let directory = scheme_directory("missing-theme");
        let theme = ThemeSettings {
            name: Some("absent".to_owned()),
            scheme_directory: directory.clone(),
            ..ThemeSettings::default()
        };
        let error = read_theme_scheme(&theme).unwrap_err();
        fs::remove_dir_all(&directory).unwrap();
        assert_eq!(
            error.to_string(),
            format!(
                "cannot read the theme {}: No such file or directory (os error 2)",
                directory.join("absent.yaml").display()
            )
        );
    }
}
