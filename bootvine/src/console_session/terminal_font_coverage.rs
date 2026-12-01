use std::env;

use bootvine_screen::{
    boot_view::console_palette::{ConsoleLook, ConsolePalette},
    screen_settings::font_glyphs::Glyphs,
};
use tracing::info;

const TERMINAL_FONT_VARIABLE: &str = "BOOTVINE_TERMINAL_FONT";
const COLOR_TERMINAL_VARIABLE: &str = "COLORTERM";
const TRUE_COLOR_NAMES: [&str; 2] = ["truecolor", "24bit"];

pub(super) fn probe_hosted_terminal_look() -> ConsoleLook {
    let palette = match env::var_os(COLOR_TERMINAL_VARIABLE) {
        Some(color_terminal)
            if TRUE_COLOR_NAMES
                .iter()
                .any(|true_color_name| color_terminal == *true_color_name) =>
        {
            ConsolePalette::TrueColorTerminal
        }
        Some(_) | None => ConsolePalette::Terminal,
    };
    info!(palette = ?palette, "picked the palette for the terminal");
    ConsoleLook {
        glyphs: probe_hosted_terminal_glyphs(),
        palette,
    }
}

fn probe_hosted_terminal_glyphs() -> Glyphs {
    let glyphs = if let Some(font_name) = env::var_os(TERMINAL_FONT_VARIABLE) {
        fontconfig_probe::glyphs_for_font(&font_name)
    } else {
        info!("no terminal font named, assuming it covers every glyph");
        Glyphs::default()
    };
    info!(
        done = %glyphs.done,
        failed = %glyphs.failed,
        running_mark = %glyphs.running_mark,
        stage_current = %glyphs.stage_current,
        stage_upcoming = %glyphs.stage_upcoming,
        bead = %glyphs.bead,
        separator = %glyphs.separator.trim(),
        icons = ?glyphs.icons,
        spinner = %glyphs.spinner[0],
        "picked glyphs for the terminal font"
    );
    glyphs
}

#[cfg(not(feature = "fontconfig"))]
mod fontconfig_probe {
    use std::ffi::OsStr;

    use bootvine_screen::screen_settings::font_glyphs::Glyphs;
    use tracing::info;

    pub(super) fn glyphs_for_font(font_name: &OsStr) -> Glyphs {
        info!(font = %font_name.display(), "built without fontconfig, assuming the terminal font covers every glyph");
        Glyphs::default()
    }
}

#[cfg(feature = "fontconfig")]
mod fontconfig_probe {
    use std::ffi::OsStr;

    use bootvine_screen::screen_settings::font_glyphs::Glyphs;
    use tracing::warn;

    use crate::console_session::fontconfig_library::sorted_font_coverage;

    pub(super) fn glyphs_for_font(font_name: &OsStr) -> Glyphs {
        match sorted_font_coverage(font_name) {
            Ok(coverage) => Glyphs::fitting(|symbol| coverage.contains(symbol)),
            Err(error) => {
                warn!(font = %font_name.display(), error = %error, "cannot read which glyphs the terminal font covers");
                Glyphs::default()
            }
        }
    }
}
