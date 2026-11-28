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
    use std::{
        ffi::{CString, NulError, OsStr},
        os::unix::ffi::OsStrExt,
        ptr,
    };

    use bootvine_screen::screen_settings::font_glyphs::Glyphs;
    use fontconfig_sys::{
        Fc, FcCharSet, FcConfig, FcFontSet, FcMatchPattern, FcPattern, FcResultMatch,
        statics::LIB_RESULT,
    };
    use tracing::warn;

    #[derive(Debug, thiserror::Error)]
    enum FontProbeError {
        #[error("libfontconfig could not be loaded")]
        LibraryMissing,
        #[error("the font name contains a NUL byte")]
        NulInFontName(#[from] NulError),
        #[error("fontconfig could not load its configuration and fonts")]
        ConfigUnloadable,
        #[error("fontconfig could not parse the font name")]
        FontNameUnparsable,
        #[error("fontconfig found no font for the font name")]
        NoFontMatched,
    }

    struct FontconfigQuery {
        library: &'static Fc,
        config: *mut FcConfig,
        pattern: *mut FcPattern,
        sorted_fonts: *mut FcFontSet,
        coverage: *mut FcCharSet,
    }

    impl FontconfigQuery {
        fn new(library: &'static Fc) -> Self {
            Self {
                library,
                config: ptr::null_mut(),
                pattern: ptr::null_mut(),
                sorted_fonts: ptr::null_mut(),
                coverage: ptr::null_mut(),
            }
        }

        fn covers(&self, symbol: char) -> bool {
            unsafe { (self.library.FcCharSetHasChar)(self.coverage, u32::from(symbol)) != 0 }
        }
    }

    impl Drop for FontconfigQuery {
        fn drop(&mut self) {
            unsafe {
                if !self.coverage.is_null() {
                    (self.library.FcCharSetDestroy)(self.coverage);
                }
                if !self.sorted_fonts.is_null() {
                    (self.library.FcFontSetDestroy)(self.sorted_fonts);
                }
                if !self.pattern.is_null() {
                    (self.library.FcPatternDestroy)(self.pattern);
                }
                if !self.config.is_null() {
                    (self.library.FcConfigDestroy)(self.config);
                }
            }
        }
    }

    pub(super) fn glyphs_for_font(font_name: &OsStr) -> Glyphs {
        match probed_glyphs(font_name) {
            Ok(glyphs) => glyphs,
            Err(error) => {
                warn!(font = %font_name.display(), error = %error, "cannot read which glyphs the terminal font covers");
                Glyphs::default()
            }
        }
    }

    fn probed_glyphs(font_name: &OsStr) -> Result<Glyphs, FontProbeError> {
        let library = match &*LIB_RESULT {
            Ok(library) => library,
            Err(error) => {
                warn!(error = %error, "cannot load libfontconfig");
                return Err(FontProbeError::LibraryMissing);
            }
        };
        let family = CString::new(font_name.as_bytes())?;
        let mut query = FontconfigQuery::new(library);
        query.config = unsafe { (library.FcInitLoadConfigAndFonts)() };
        if query.config.is_null() {
            return Err(FontProbeError::ConfigUnloadable);
        }
        query.pattern = unsafe { (library.FcNameParse)(family.as_ptr().cast()) };
        if query.pattern.is_null() {
            return Err(FontProbeError::FontNameUnparsable);
        }
        let mut sort_outcome = FcResultMatch;
        unsafe {
            (library.FcConfigSubstitute)(query.config, query.pattern, FcMatchPattern);
            (library.FcDefaultSubstitute)(query.pattern);
            query.sorted_fonts = (library.FcFontSort)(
                query.config,
                query.pattern,
                1,
                &raw mut query.coverage,
                &raw mut sort_outcome,
            );
        }
        if query.sorted_fonts.is_null() || query.coverage.is_null() || sort_outcome != FcResultMatch
        {
            return Err(FontProbeError::NoFontMatched);
        }
        Ok(Glyphs::fitting(|symbol| query.covers(symbol)))
    }
}
