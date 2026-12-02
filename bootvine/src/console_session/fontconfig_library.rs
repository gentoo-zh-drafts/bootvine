use std::{
    ffi::{CString, NulError, OsStr},
    os::unix::ffi::OsStrExt,
    ptr::{self, NonNull},
};

use fontconfig_sys::{Fc, FcCharSet, FcMatchPattern, FcResultMatch, statics::LIB_RESULT};
use tracing::warn;

#[derive(Debug, thiserror::Error)]
pub(super) enum FontProbeError {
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
    #[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.pointer.as_ptr()) }
    }
}

pub(super) struct FontCoverage {
    library: &'static Fc,
    character_set: FontconfigObject<FcCharSet>,
}

impl FontCoverage {
    #[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
    pub(super) fn contains(&self, symbol: char) -> bool {
        unsafe {
            (self.library.FcCharSetHasChar)(self.character_set.as_ptr(), u32::from(symbol)) != 0
        }
    }
}

fn loaded_library() -> Result<&'static Fc, FontProbeError> {
    match &*LIB_RESULT {
        Ok(library) => Ok(library),
        Err(error) => {
            warn!(error = %error, "cannot load libfontconfig");
            Err(FontProbeError::LibraryMissing)
        }
    }
}

#[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
pub(super) fn sorted_font_coverage(font_name: &OsStr) -> Result<FontCoverage, FontProbeError> {
    let library = loaded_library()?;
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
    let character_set = FontconfigObject::adopt(
        raw_coverage,
        *library.FcCharSetDestroy,
        FontProbeError::NoFontMatched,
    )?;
    if sort_outcome != FcResultMatch {
        return Err(FontProbeError::NoFontMatched);
    }
    Ok(FontCoverage {
        library,
        character_set,
    })
}
