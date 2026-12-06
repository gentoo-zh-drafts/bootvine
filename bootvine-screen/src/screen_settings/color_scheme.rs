use ratatui_core::style::Color;
use serde::{Deserialize, Serialize};

use crate::{
    boot_view::console_palette::ConsolePalette,
    screen_settings::{
        base16_scheme::{Base16Scheme, Base16Slot},
        semantic_palette::{
            SemanticColor::{
                self, Accent, Background, Dim, Done, Emphasis, Failed, Highlight, Info, Line,
                Muted, Running, Waiting,
            },
            SemanticPalette,
        },
    },
};

macro_rules! role_colors {
    ($name:ident, $deserialize_bound:literal { $($role:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
        #[serde(
            default,
            deny_unknown_fields,
            rename_all = "kebab-case",
            bound(deserialize = $deserialize_bound)
        )]
        pub struct $name<RoleValue> {
            $(pub $role: RoleValue,)+
        }

        impl<RoleValue: Copy> $name<RoleValue> {
            fn mapped(self, to_color: impl Fn(RoleValue) -> Color) -> $name<Color> {
                $name { $($role: to_color(self.$role),)+ }
            }
        }
    };
}

role_colors!(
    HeaderColors,
    "RoleValue: Deserialize<'de>, HeaderColors<RoleValue>: Default"
    {
    origin,
    separators,
    total_time,
    segment_text,
    host_background,
    system_background,
    generation_background,
    kernel_background,
});

role_colors!(
    StageColors,
    "RoleValue: Deserialize<'de>, StageColors<RoleValue>: Default"
    {
    branches,
    finished_label,
    finished_time,
    unit_count,
    failed_count,
    current,
});

role_colors!(
    TreeColors,
    "RoleValue: Deserialize<'de>, TreeColors<RoleValue>: Default"
    {
    branches,
    columns,
    target,
    current_stage,
    reached_stage,
    running_unit,
    running_marker,
    waiting_unit,
    waiting_marker,
    finished_unit,
    finished_marker,
    failed_unit,
    overflow,
});

role_colors!(
    TimelineColors,
    "RoleValue: Deserialize<'de>, TimelineColors<RoleValue>: Default"
    {
    rule,
    title,
    axis,
    milestone,
    finished,
    finished_label,
    failed,
    queued_bar,
    running,
    running_label,
});

role_colors!(
    FailureColors,
    "RoleValue: Deserialize<'de>, FailureColors<RoleValue>: Default"
    {
    rule,
    title,
    unit,
    reason,
    log,
    overflow,
});

role_colors!(
    FooterColors,
    "RoleValue: Deserialize<'de>, FooterColors<RoleValue>: Default"
    {
    rule,
    done,
    running,
    waiting,
    failed,
    no_failures,
});

role_colors!(
    PasswordColors,
    "RoleValue: Deserialize<'de>, PasswordColors<RoleValue>: Default"
    {
    frame,
    message,
    hint,
    checking,
    rejected,
    backdrop,
});

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    default,
    deny_unknown_fields,
    rename_all = "kebab-case",
    bound(
        deserialize = "Colors<RoleValue>: Default, HeaderColors<RoleValue>: Deserialize<'de>, \
                       StageColors<RoleValue>: Deserialize<'de>, TreeColors<RoleValue>: \
                       Deserialize<'de>, TimelineColors<RoleValue>: Deserialize<'de>, \
                       FailureColors<RoleValue>: Deserialize<'de>, FooterColors<RoleValue>: \
                       Deserialize<'de>, PasswordColors<RoleValue>: Deserialize<'de>"
    )
)]
pub struct Colors<RoleValue> {
    pub header: HeaderColors<RoleValue>,
    pub stages: StageColors<RoleValue>,
    pub tree: TreeColors<RoleValue>,
    pub timeline: TimelineColors<RoleValue>,
    pub failures: FailureColors<RoleValue>,
    pub footer: FooterColors<RoleValue>,
    pub password: PasswordColors<RoleValue>,
}

pub type ResolvedColors = Colors<Color>;

impl<RoleValue: Copy> Colors<RoleValue> {
    #[must_use]
    pub fn mapped(self, to_color: impl Fn(RoleValue) -> Color) -> ResolvedColors {
        Colors {
            header: self.header.mapped(&to_color),
            stages: self.stages.mapped(&to_color),
            tree: self.tree.mapped(&to_color),
            timeline: self.timeline.mapped(&to_color),
            failures: self.failures.mapped(&to_color),
            footer: self.footer.mapped(&to_color),
            password: self.password.mapped(&to_color),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColorSettings {
    pub roles: Colors<SemanticColor>,
    pub palette: SemanticPalette<Base16Slot>,
    pub console_palette: SemanticPalette<Color>,
    pub theme: Base16Scheme,
}

impl ColorSettings {
    #[must_use]
    pub fn resolved(&self, palette: ConsolePalette) -> ResolvedColors {
        match palette {
            ConsolePalette::TrueColorTerminal => self
                .roles
                .mapped(|name| self.theme.color_in_slot(self.palette.value_of(name))),
            ConsolePalette::Terminal
            | ConsolePalette::SixteenColorVt
            | ConsolePalette::EightColorVt => {
                let mut console_colors = self
                    .roles
                    .mapped(|name| self.console_palette.value_of(name));
                console_colors.header = HeaderColors {
                    host_background: Color::Reset,
                    system_background: Color::Reset,
                    generation_background: Color::Reset,
                    kernel_background: Color::Reset,
                    ..console_colors.header
                };
                console_colors
            }
        }
    }
}

impl Default for Colors<SemanticColor> {
    fn default() -> Self {
        Self {
            header: HeaderColors::default(),
            stages: StageColors::default(),
            tree: TreeColors::default(),
            timeline: TimelineColors::default(),
            failures: FailureColors::default(),
            footer: FooterColors::default(),
            password: PasswordColors::default(),
        }
    }
}

impl Default for HeaderColors<SemanticColor> {
    fn default() -> Self {
        Self {
            origin: Emphasis,
            separators: Dim,
            total_time: Emphasis,
            segment_text: Background,
            host_background: Info,
            system_background: Highlight,
            generation_background: Accent,
            kernel_background: Done,
        }
    }
}

impl Default for StageColors<SemanticColor> {
    fn default() -> Self {
        Self {
            branches: Dim,
            finished_label: Muted,
            finished_time: Done,
            unit_count: Muted,
            failed_count: Failed,
            current: Highlight,
        }
    }
}

impl Default for TreeColors<SemanticColor> {
    fn default() -> Self {
        Self {
            branches: Dim,
            columns: Dim,
            target: Accent,
            current_stage: Highlight,
            reached_stage: Done,
            running_unit: Emphasis,
            running_marker: Running,
            waiting_unit: Muted,
            waiting_marker: Waiting,
            finished_unit: Dim,
            finished_marker: Done,
            failed_unit: Failed,
            overflow: Muted,
        }
    }
}

impl Default for TimelineColors<SemanticColor> {
    fn default() -> Self {
        Self {
            rule: Line,
            title: Info,
            axis: Dim,
            milestone: Accent,
            finished: Done,
            finished_label: Muted,
            failed: Failed,
            queued_bar: Muted,
            running: Running,
            running_label: Emphasis,
        }
    }
}

impl Default for FailureColors<SemanticColor> {
    fn default() -> Self {
        Self {
            rule: Line,
            title: Failed,
            unit: Failed,
            reason: Emphasis,
            log: Muted,
            overflow: Dim,
        }
    }
}

impl Default for FooterColors<SemanticColor> {
    fn default() -> Self {
        Self {
            rule: Line,
            done: Done,
            running: Running,
            waiting: Waiting,
            failed: Failed,
            no_failures: Muted,
        }
    }
}

impl Default for PasswordColors<SemanticColor> {
    fn default() -> Self {
        Self {
            frame: Highlight,
            message: Emphasis,
            hint: Dim,
            checking: Muted,
            rejected: Failed,
            backdrop: Line,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truecolor_terminals_draw_the_theme_through_the_palette() {
        let settings = ColorSettings {
            palette: SemanticPalette {
                running: Base16Slot::Base0A,
                ..SemanticPalette::default()
            },
            ..ColorSettings::default()
        };
        let truecolor = settings.resolved(ConsolePalette::TrueColorTerminal);
        let running_yellow = Base16Scheme::default().color_in_slot(Base16Slot::Base0A);
        assert_eq!(truecolor.tree.running_marker, running_yellow);
        assert_eq!(truecolor.footer.running, running_yellow);
        assert_eq!(truecolor.timeline.running, running_yellow);
        assert_eq!(
            settings.resolved(ConsolePalette::SixteenColorVt),
            ColorSettings::default().resolved(ConsolePalette::SixteenColorVt)
        );
    }

    #[test]
    fn the_console_palette_only_reaches_the_console() {
        let settings = ColorSettings {
            console_palette: SemanticPalette {
                waiting: Color::LightBlue,
                ..SemanticPalette::default()
            },
            ..ColorSettings::default()
        };
        assert_eq!(
            settings
                .resolved(ConsolePalette::SixteenColorVt)
                .tree
                .waiting_marker,
            Color::LightBlue
        );
        assert_eq!(
            settings.resolved(ConsolePalette::TrueColorTerminal),
            ColorSettings::default().resolved(ConsolePalette::TrueColorTerminal)
        );
    }

    #[test]
    fn header_segments_stay_off_without_truecolor() {
        let header = ColorSettings::default()
            .resolved(ConsolePalette::SixteenColorVt)
            .header;
        assert_eq!(header.host_background, Color::Reset);
        assert_eq!(header.kernel_background, Color::Reset);
        assert_eq!(
            ColorSettings::default()
                .resolved(ConsolePalette::TrueColorTerminal)
                .header
                .host_background,
            Base16Scheme::default().color_in_slot(Base16Slot::Base0D)
        );
    }
}
