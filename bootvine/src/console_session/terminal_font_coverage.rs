#[cfg(not(feature = "fontconfig"))]
use std::convert::Infallible;
use std::env;

#[cfg(feature = "fontconfig")]
pub use fontconfig_probe::{
    GlyphProbeError, GlyphProbeError as TerminalFontError, probe_hosted_terminal_glyphs,
};
#[cfg(not(feature = "fontconfig"))]
pub type TerminalFontError = Infallible;
use bootvine_screen::{
    boot_view::console_palette::ConsolePalette, screen_settings::font_glyphs::Glyphs,
};
use tracing::info;

const TERMINAL_FONT_VARIABLE: &str = "BOOTVINE_TERMINAL_FONT";
const COLOR_TERMINAL_VARIABLE: &str = "COLORTERM";
const TRUE_COLOR_NAMES: [&str; 2] = ["truecolor", "24bit"];

pub(super) fn probe_hosted_terminal_palette() -> ConsolePalette {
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
    palette
}

fn log_picked_glyphs(glyphs: &Glyphs) {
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
}

#[cfg(not(feature = "fontconfig"))]
pub(super) fn probe_hosted_terminal_glyphs() -> Glyphs {
    if let Some(font_name) = env::var_os(TERMINAL_FONT_VARIABLE) {
        info!(font = %font_name.display(), "built without fontconfig, assuming the terminal font covers every glyph");
    } else {
        info!("no terminal font named, assuming it covers every glyph");
    }
    let glyphs = Glyphs::default();
    log_picked_glyphs(&glyphs);
    glyphs
}

#[cfg(feature = "fontconfig")]
mod fontconfig_probe {
    use std::env;

    use bootvine_screen::screen_settings::font_glyphs::Glyphs;
    use tracing::info;

    use super::{TERMINAL_FONT_VARIABLE, log_picked_glyphs};
    use crate::console_session::fontconfig_library::{
        FontProbeError, FontconfigLookup, LibraryLoadError, open_fontconfig_library,
        sorted_font_coverage,
    };

    #[derive(Debug, thiserror::Error)]
    pub enum GlyphProbeError {
        #[error("cannot load libfontconfig: {0}")]
        LibraryUnloadable(#[from] LibraryLoadError),
        #[error("cannot read which glyphs the font in {TERMINAL_FONT_VARIABLE} covers: {0}")]
        CoverageUnreadable(#[from] FontProbeError),
    }

    pub fn probe_hosted_terminal_glyphs() -> Result<Glyphs, GlyphProbeError> {
        let glyphs = terminal_font_glyphs()?;
        log_picked_glyphs(&glyphs);
        Ok(glyphs)
    }

    fn terminal_font_glyphs() -> Result<Glyphs, GlyphProbeError> {
        let Some(font_name) = env::var_os(TERMINAL_FONT_VARIABLE) else {
            info!("no terminal font named, assuming it covers every glyph");
            return Ok(Glyphs::default());
        };
        info!(font = %font_name.display(), "reading which glyphs the terminal font covers");
        let library = match open_fontconfig_library()? {
            FontconfigLookup::Loaded(library) => library,
            FontconfigLookup::AbsentFromSearchPath => {
                info!(
                    "no libfontconfig in the library search path, assuming the terminal font \
                     covers every glyph"
                );
                return Ok(Glyphs::default());
            }
        };
        let coverage = sorted_font_coverage(&library, &font_name)?;
        Ok(Glyphs::fitting(|symbol| coverage.contains(symbol)))
    }
}
