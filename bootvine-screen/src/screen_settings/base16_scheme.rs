use std::{
    collections::BTreeMap,
    error::Error,
    fmt::{self, Display, Formatter},
    path::PathBuf,
    str::FromStr,
};

use ratatui_core::style::Color;
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[repr(usize)]
pub enum Base16Slot {
    #[serde(rename = "base00")]
    Base00,
    #[serde(rename = "base01")]
    Base01,
    #[serde(rename = "base02")]
    Base02,
    #[serde(rename = "base03")]
    Base03,
    #[serde(rename = "base04")]
    Base04,
    #[serde(rename = "base05")]
    Base05,
    #[serde(rename = "base06")]
    Base06,
    #[serde(rename = "base07")]
    Base07,
    #[serde(rename = "base08")]
    Base08,
    #[serde(rename = "base09")]
    Base09,
    #[serde(rename = "base0A", alias = "base0a")]
    Base0A,
    #[serde(rename = "base0B", alias = "base0b")]
    Base0B,
    #[serde(rename = "base0C", alias = "base0c")]
    Base0C,
    #[serde(rename = "base0D", alias = "base0d")]
    Base0D,
    #[serde(rename = "base0E", alias = "base0e")]
    Base0E,
    #[serde(rename = "base0F", alias = "base0f")]
    Base0F,
}

pub const ALL_BASE16_SLOTS: [Base16Slot; 16] = [
    Base16Slot::Base00,
    Base16Slot::Base01,
    Base16Slot::Base02,
    Base16Slot::Base03,
    Base16Slot::Base04,
    Base16Slot::Base05,
    Base16Slot::Base06,
    Base16Slot::Base07,
    Base16Slot::Base08,
    Base16Slot::Base09,
    Base16Slot::Base0A,
    Base16Slot::Base0B,
    Base16Slot::Base0C,
    Base16Slot::Base0D,
    Base16Slot::Base0E,
    Base16Slot::Base0F,
];

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "BTreeMap<Base16Slot, HexColor>")]
pub struct Base16Scheme {
    slot_colors: [Color; 16],
}

impl Default for Base16Scheme {
    fn default() -> Self {
        Self {
            slot_colors: [
                Color::Rgb(0x2e, 0x34, 0x40),
                Color::Rgb(0x3b, 0x42, 0x52),
                Color::Rgb(0x43, 0x4c, 0x5e),
                Color::Rgb(0x4c, 0x56, 0x6a),
                Color::Rgb(0xd8, 0xde, 0xe9),
                Color::Rgb(0xe5, 0xe9, 0xf0),
                Color::Rgb(0xec, 0xef, 0xf4),
                Color::Rgb(0x8f, 0xbc, 0xbb),
                Color::Rgb(0xbf, 0x61, 0x6a),
                Color::Rgb(0xd0, 0x87, 0x70),
                Color::Rgb(0xeb, 0xcb, 0x8b),
                Color::Rgb(0xa3, 0xbe, 0x8c),
                Color::Rgb(0x88, 0xc0, 0xd0),
                Color::Rgb(0x81, 0xa1, 0xc1),
                Color::Rgb(0xb4, 0x8e, 0xad),
                Color::Rgb(0x5e, 0x81, 0xac),
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingSchemeSlot {
    pub slot: Base16Slot,
}

impl Display for MissingSchemeSlot {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the scheme has no {} slot",
            format!("{:?}", self.slot).to_lowercase()
        )
    }
}

impl Error for MissingSchemeSlot {}

impl TryFrom<BTreeMap<Base16Slot, HexColor>> for Base16Scheme {
    type Error = MissingSchemeSlot;

    fn try_from(scheme_slots: BTreeMap<Base16Slot, HexColor>) -> Result<Self, Self::Error> {
        let mut slot_colors = [Color::Reset; 16];
        ALL_BASE16_SLOTS.iter().try_for_each(|&slot| {
            let &HexColor(color) = scheme_slots.get(&slot).ok_or(MissingSchemeSlot { slot })?;
            slot_colors[slot as usize] = color;
            Ok(())
        })?;
        Ok(Self { slot_colors })
    }
}

impl Base16Scheme {
    #[must_use]
    pub fn color_in_slot(&self, slot: Base16Slot) -> Color {
        self.slot_colors[slot as usize]
    }

    #[must_use]
    pub fn with_slot_overrides(mut self, overrides: &BTreeMap<Base16Slot, Color>) -> Self {
        overrides
            .iter()
            .for_each(|(&slot, &color)| self.slot_colors[slot as usize] = color);
        self
    }

    fn slot_table(&self) -> BTreeMap<Base16Slot, Color> {
        ALL_BASE16_SLOTS
            .into_iter()
            .fold(BTreeMap::new(), |mut slot_table, slot| {
                slot_table.insert(slot, self.color_in_slot(slot));
                slot_table
            })
    }
}

#[derive(Deserialize)]
struct TintedSchemeFile {
    palette: Base16Scheme,
}

impl FromStr for Base16Scheme {
    type Err = SchemeParseError;

    fn from_str(scheme_yaml: &str) -> Result<Self, Self::Err> {
        Ok(serde_saphyr::from_str::<TintedSchemeFile>(scheme_yaml)?.palette)
    }
}

#[derive(Clone, Copy, Deserialize)]
struct HexColor(#[serde(deserialize_with = "scheme_hex_color")] Color);

fn scheme_hex_color<'de, ColorDeserializer: Deserializer<'de>>(
    deserializer: ColorDeserializer,
) -> Result<Color, ColorDeserializer::Error> {
    let hex_text = String::deserialize(deserializer)?;
    let digits = hex_text.strip_prefix('#').unwrap_or(&hex_text);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ColorDeserializer::Error::custom(format!(
            "expected a colour like \"#1a1b26\" or \"1a1b26\", found \"{hex_text}\""
        )));
    }
    let packed_rgb = u32::from_str_radix(digits, 16).map_err(ColorDeserializer::Error::custom)?;
    Ok(Color::from_u32(packed_rgb))
}

fn slot_overrides<'de, MapDeserializer: Deserializer<'de>>(
    deserializer: MapDeserializer,
) -> Result<BTreeMap<Base16Slot, Color>, MapDeserializer::Error> {
    Ok(BTreeMap::<Base16Slot, HexColor>::deserialize(deserializer)?
        .into_iter()
        .fold(BTreeMap::new(), |mut overrides, (slot, HexColor(color))| {
            overrides.insert(slot, color);
            overrides
        }))
}

pub type SchemeParseError = serde_saphyr::Error;

pub const DEFAULT_SCHEME_DIRECTORY: &str = "/usr/share/themes";

fn default_scheme_directory() -> PathBuf {
    PathBuf::from(DEFAULT_SCHEME_DIRECTORY)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub struct ThemeSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default = "default_scheme_directory")]
    pub scheme_directory: PathBuf,
    #[serde(flatten, deserialize_with = "slot_overrides")]
    pub slot_overrides: BTreeMap<Base16Slot, Color>,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            name: None,
            scheme_directory: default_scheme_directory(),
            slot_overrides: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemeSource {
    BuiltinScheme,
    SchemeFile(PathBuf),
}

impl ThemeSettings {
    #[must_use]
    pub fn scheme_source(&self) -> SchemeSource {
        self.name
            .as_ref()
            .map_or(SchemeSource::BuiltinScheme, |name| {
                SchemeSource::SchemeFile(self.scheme_directory.join(format!("{name}.yaml")))
            })
    }

    #[must_use]
    pub fn printed_default() -> Self {
        Self {
            slot_overrides: Base16Scheme::default().slot_table(),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINTED_SCHEME: &str =
        "system: \"base16\"\nname: \"Test\"\nauthor: \"someone\"\nvariant: \"dark\"\npalette:\n  \
         base00: \"#000000\"\n  base01: \"#111111\"\n  base02: \"#222222\"\n  base03: \
         \"#333333\"\n  base04: \"#444444\"\n  base05: \"#555555\"\n  base06: \"#666666\"\n  \
         base07: \"#777777\"\n  base08: \"#880000\"\n  base09: \"#999999\"\n  base0A: \
         \"#aaaaaa\"\n  base0B: \"#bbbbbb\"\n  base0C: \"#cccccc\"\n  base0D: \"#dddddd\"\n  \
         base0E: \"#eeeeee\"\n  base0F: \"#ffffff\"\n";

    #[test]
    fn the_builtin_scheme_is_the_published_nord() {
        assert_eq!(
            include_str!("nord.yaml").parse::<Base16Scheme>().unwrap(),
            Base16Scheme::default()
        );
    }

    #[test]
    fn tinted_schemes_read_the_palette_map() {
        let scheme: Base16Scheme = TINTED_SCHEME.parse().unwrap();
        assert_eq!(
            scheme.color_in_slot(Base16Slot::Base00),
            Color::Rgb(0, 0, 0)
        );
        assert_eq!(
            scheme.color_in_slot(Base16Slot::Base08),
            Color::Rgb(0x88, 0, 0)
        );
        assert_eq!(
            scheme.color_in_slot(Base16Slot::Base0A),
            Color::Rgb(0xaa, 0xaa, 0xaa)
        );
    }

    #[test]
    fn schemes_missing_a_slot_are_rejected() {
        let error = TINTED_SCHEME
            .replace("  base0F: \"#ffffff\"\n", "")
            .parse::<Base16Scheme>()
            .expect_err("a scheme without base0F");
        assert!(error.to_string().contains("base0f"), "{error}");
    }

    #[test]
    fn overrides_replace_only_their_slots() {
        let overridden = Base16Scheme::default().with_slot_overrides(&BTreeMap::from([(
            Base16Slot::Base08,
            Color::Rgb(255, 0, 0),
        )]));
        assert_eq!(
            overridden.color_in_slot(Base16Slot::Base08),
            Color::Rgb(255, 0, 0)
        );
        assert_eq!(
            overridden.color_in_slot(Base16Slot::Base0D),
            Base16Scheme::default().color_in_slot(Base16Slot::Base0D)
        );
    }

    #[test]
    fn a_named_theme_points_into_the_scheme_directory() {
        let settings = ThemeSettings {
            name: Some("catppuccin-mocha".to_owned()),
            ..ThemeSettings::default()
        };
        assert_eq!(
            settings.scheme_source(),
            SchemeSource::SchemeFile(PathBuf::from("/usr/share/themes/catppuccin-mocha.yaml"))
        );
        assert_eq!(
            ThemeSettings::default().scheme_source(),
            SchemeSource::BuiltinScheme
        );
    }
}
