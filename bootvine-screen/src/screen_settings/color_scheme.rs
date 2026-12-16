use ratatui_core::style::Color;
use serde::{Deserialize, Deserializer, Serializer, de::Error};

const PALETTE_SLOTS: [Color; 16] = [
    Color::Black,
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::Gray,
    Color::DarkGray,
    Color::LightRed,
    Color::LightGreen,
    Color::LightYellow,
    Color::LightBlue,
    Color::LightMagenta,
    Color::LightCyan,
    Color::White,
];

fn read_palette_slot<'de, ConfigReader: Deserializer<'de>>(
    config_reader: ConfigReader,
) -> Result<Color, ConfigReader::Error> {
    let slot_number = u8::deserialize(config_reader)?;
    PALETTE_SLOTS
        .get(usize::from(slot_number))
        .copied()
        .ok_or_else(|| ConfigReader::Error::custom("palette slots go from 0 to 15"))
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde serialize_with passes the field by reference"
)]
fn write_palette_slot<ConfigWriter: Serializer>(
    color: &Color,
    config_writer: ConfigWriter,
) -> Result<ConfigWriter::Ok, ConfigWriter::Error> {
    let slot_number = PALETTE_SLOTS
        .iter()
        .position(|palette_color| palette_color == color)
        .expect("part colors only hold palette slots");
    config_writer.serialize_u8(u8::try_from(slot_number).expect("16 slots fit in a byte"))
}

macro_rules! part_colors {
    ($name:ident { $($part:ident: $default_slot:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, PartialEq, Eq)]
        #[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
        pub struct $name {
            $(
                #[serde(deserialize_with = "read_palette_slot", serialize_with = "write_palette_slot")]
                pub $part: Color,
            )+
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($part: PALETTE_SLOTS[$default_slot],)+ }
            }
        }
    };
}

part_colors!(HeaderColors {
    origin: 15,
    separators: 8,
    total_time: 15,
    segment_text: 0,
    host_background: 7,
    system_background: 3,
    generation_background: 6,
    kernel_background: 2,
});

part_colors!(StageColors {
    branches: 8,
    finished_label: 7,
    finished_time: 2,
    unit_count: 7,
    failed_count: 9,
    current: 3,
});

part_colors!(TreeColors {
    branches: 8,
    columns: 8,
    target: 6,
    current_stage: 3,
    reached_stage: 2,
    running_unit: 15,
    running_marker: 3,
    waiting_unit: 7,
    waiting_marker: 7,
    finished_unit: 8,
    finished_marker: 2,
    failed_unit: 9,
    overflow: 7,
});

part_colors!(TimelineColors {
    rule: 8,
    title: 7,
    axis: 8,
    milestone: 6,
    finished: 2,
    finished_label: 7,
    failed: 9,
    queued_bar: 7,
    running: 3,
    running_label: 15,
});

part_colors!(FailureColors {
    rule: 8,
    title: 9,
    unit: 9,
    error_line: 1,
    warning_line: 3,
    log: 7,
    reason: 8,
    overflow: 8,
});

part_colors!(FooterColors {
    rule: 8,
    done: 2,
    running: 3,
    waiting: 7,
    failed: 9,
    no_failures: 7,
});

part_colors!(PasswordColors {
    frame: 3,
    message: 15,
    hint: 8,
    checking: 7,
    backdrop: 8,
});

#[derive(Clone, Copy, Debug, Default, Deserialize, serde::Serialize, PartialEq, Eq)]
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
