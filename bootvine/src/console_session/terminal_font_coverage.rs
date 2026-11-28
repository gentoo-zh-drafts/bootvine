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
        ptr::{self, NonNull},
    };

    use bootvine_screen::screen_settings::font_glyphs::Glyphs;
    use fontconfig_sys::{FcCharSet, FcMatchPattern, FcResultMatch, statics::LIB_RESULT};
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

    struct FontconfigObject<Object> {
        pointer: NonNull<Object>,
        destroy: unsafe extern "C" fn(*mut Object),
    }

    impl<Object> FontconfigObject<Object> {
        fn adopt(
            raw_pointer: *mut Object,
            destroy: unsafe extern "C" fn(*mut Object),
            absent: FontProbeError,
        ) -> Result<Self, FontProbeError> {
            let Some(pointer) = NonNull::new(raw_pointer) else {
                return Err(absent);
            };
            Ok(Self { pointer, destroy })
        }

        fn as_ptr(&self) -> *mut Object {
            self.pointer.as_ptr()
        }
    }

    impl<Object> Drop for FontconfigObject<Object> {
        fn drop(&mut self) {
            unsafe { (self.destroy)(self.pointer.as_ptr()) }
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
        let config = FontconfigObject::adopt(
            unsafe { (library.FcInitLoadConfigAndFonts)() },
            *library.FcConfigDestroy,
            FontProbeError::ConfigUnloadable,
        )?;
        let pattern = FontconfigObject::adopt(
            unsafe { (library.FcNameParse)(family.as_ptr().cast()) },
            *library.FcPatternDestroy,
            FontProbeError::FontNameUnparsable,
        )?;
        let mut raw_coverage: *mut FcCharSet = ptr::null_mut();
        let mut sort_outcome = FcResultMatch;
        let raw_sorted_fonts = unsafe {
            (library.FcConfigSubstitute)(config.as_ptr(), pattern.as_ptr(), FcMatchPattern);
            (library.FcDefaultSubstitute)(pattern.as_ptr());
            (library.FcFontSort)(
                config.as_ptr(),
                pattern.as_ptr(),
                1,
                &raw mut raw_coverage,
                &raw mut sort_outcome,
            )
        };
        let _sorted_fonts = FontconfigObject::adopt(
            raw_sorted_fonts,
            *library.FcFontSetDestroy,
            FontProbeError::NoFontMatched,
        )?;
        let coverage = FontconfigObject::adopt(
            raw_coverage,
            *library.FcCharSetDestroy,
            FontProbeError::NoFontMatched,
        )?;
        if sort_outcome != FcResultMatch {
            return Err(FontProbeError::NoFontMatched);
        }
        Ok(Glyphs::fitting(|symbol| unsafe {
            (library.FcCharSetHasChar)(coverage.as_ptr(), u32::from(symbol)) != 0
        }))
    }
}
