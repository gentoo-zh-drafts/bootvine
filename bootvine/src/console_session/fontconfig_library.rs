use std::{
    env::{self, VarError},
    ffi::{CStr, CString, NulError, OsStr, OsString},
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr::{self, NonNull},
    string::FromUtf8Error,
};

use dlib::DlError;
use fontconfig_sys::{
    Fc, FcChar8, FcCharSet, FcMatchPattern, FcPattern, FcResultMatch,
    constants::{FC_CHARSET, FC_FAMILY, FC_FILE, FC_SLANT, FC_SLANT_ROMAN, FC_WEIGHT},
};

const FONTCONFIG_LIBRARY_VARIABLE: &str = "BOOTVINE_FONTCONFIG_LIBRARY";
const FONTCONFIG_SONAME: &str = "libfontconfig.so.1";

#[derive(Debug, thiserror::Error)]
pub enum LibraryLoadError {
    #[error("{FONTCONFIG_LIBRARY_VARIABLE} is not valid Unicode")]
    PathNotUnicode(#[from] VarError),
    #[error(transparent)]
    Unopenable(#[from] DlError),
}

#[derive(Debug, thiserror::Error)]
pub enum FontProbeError {
    #[error("the font name contains a NUL byte")]
    NulInFontName(#[from] NulError),
    #[error("fontconfig could not load its configuration and fonts")]
    ConfigUnloadable,
    #[error("fontconfig could not parse the font name")]
    FontNameUnparsable,
    #[error("fontconfig found no font for the font name")]
    NoFontMatched,
    #[error("fontconfig could not build a pattern for the font name")]
    PatternUnbuildable,
    #[error("the matched font has no {property} property")]
    PropertyMissing { property: &'static str },
    #[error("the matched font has a family name that is not UTF-8")]
    FamilyNotUtf8(#[from] FromUtf8Error),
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

pub(crate) struct FontCoverage<'library> {
    library: &'library Fc,
    character_set: FontconfigObject<FcCharSet>,
}

impl FontCoverage<'_> {
    #[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
    pub(crate) fn contains(&self, symbol: char) -> bool {
        unsafe {
            (self.library.FcCharSetHasChar)(self.character_set.as_ptr(), u32::from(symbol)) != 0
        }
    }
}

pub(crate) enum FontconfigLookup {
    Loaded(Box<Fc>),
    AbsentFromSearchPath,
}

#[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
pub(crate) fn open_fontconfig_library() -> Result<FontconfigLookup, LibraryLoadError> {
    let library_path = match env::var(FONTCONFIG_LIBRARY_VARIABLE) {
        Err(VarError::NotPresent) => return open_fontconfig_from_search_path(),
        looked_up => looked_up?,
    };
    Ok(FontconfigLookup::Loaded(Box::new(unsafe {
        Fc::open(&library_path)
    }?)))
}

#[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
fn open_fontconfig_from_search_path() -> Result<FontconfigLookup, LibraryLoadError> {
    match unsafe { Fc::open(FONTCONFIG_SONAME) } {
        Err(DlError::CantOpen(_)) => Ok(FontconfigLookup::AbsentFromSearchPath),
        opened => Ok(FontconfigLookup::Loaded(Box::new(opened?))),
    }
}

#[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
pub(super) fn sorted_font_coverage<'library>(
    library: &'library Fc,
    font_name: &OsStr,
) -> Result<FontCoverage<'library>, FontProbeError> {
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

pub(crate) struct MatchedFontFile<'library> {
    pub(crate) families: Vec<String>,
    pub(crate) file: PathBuf,
    pub(crate) coverage: FontCoverage<'library>,
}

#[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
pub(crate) fn matched_font_file<'library>(
    library: &'library Fc,
    font_name: &OsStr,
    font_weight: i32,
) -> Result<MatchedFontFile<'library>, FontProbeError> {
    let family = CString::new(font_name.as_bytes())?;
    let config = FontconfigObject::adopt(
        unsafe { (library.FcInitLoadConfigAndFonts)() },
        *library.FcConfigDestroy,
        FontProbeError::ConfigUnloadable,
    )?;
    let pattern = FontconfigObject::adopt(
        unsafe { (library.FcPatternCreate)() },
        *library.FcPatternDestroy,
        FontProbeError::PatternUnbuildable,
    )?;
    let pattern_complete = unsafe {
        (library.FcPatternAddString)(pattern.as_ptr(), FC_FAMILY.as_ptr(), family.as_ptr().cast())
            != 0
            && (library.FcPatternAddInteger)(pattern.as_ptr(), FC_WEIGHT.as_ptr(), font_weight) != 0
            && (library.FcPatternAddInteger)(pattern.as_ptr(), FC_SLANT.as_ptr(), FC_SLANT_ROMAN)
                != 0
    };
    if !pattern_complete {
        return Err(FontProbeError::PatternUnbuildable);
    }
    let mut match_outcome = FcResultMatch;
    let matched_pattern = FontconfigObject::adopt(
        unsafe {
            (library.FcConfigSubstitute)(config.as_ptr(), pattern.as_ptr(), FcMatchPattern);
            (library.FcDefaultSubstitute)(pattern.as_ptr());
            (library.FcFontMatch)(config.as_ptr(), pattern.as_ptr(), &raw mut match_outcome)
        },
        *library.FcPatternDestroy,
        FontProbeError::NoFontMatched,
    )?;
    if match_outcome != FcResultMatch {
        return Err(FontProbeError::NoFontMatched);
    }
    let Some(file_bytes) = pattern_string(library, matched_pattern.as_ptr(), FC_FILE, 0) else {
        return Err(FontProbeError::PropertyMissing { property: "file" });
    };
    let families = (0..)
        .map_while(|family_index| {
            pattern_string(library, matched_pattern.as_ptr(), FC_FAMILY, family_index)
        })
        .map(String::from_utf8)
        .collect::<Result<_, _>>()?;
    let mut borrowed_character_set: *mut FcCharSet = ptr::null_mut();
    let charset_outcome = unsafe {
        (library.FcPatternGetCharSet)(
            matched_pattern.as_ptr(),
            FC_CHARSET.as_ptr(),
            0,
            &raw mut borrowed_character_set,
        )
    };
    if charset_outcome != FcResultMatch {
        return Err(FontProbeError::PropertyMissing {
            property: "charset",
        });
    }
    let character_set = FontconfigObject::adopt(
        unsafe { (library.FcCharSetCopy)(borrowed_character_set) },
        *library.FcCharSetDestroy,
        FontProbeError::PropertyMissing {
            property: "charset",
        },
    )?;
    Ok(MatchedFontFile {
        families,
        file: PathBuf::from(OsString::from_vec(file_bytes)),
        coverage: FontCoverage {
            library,
            character_set,
        },
    })
}

#[expect(unsafe_code, reason = "fontconfig is only reachable through its C API")]
fn pattern_string(
    library: &Fc,
    pattern: *mut FcPattern,
    property: &CStr,
    value_index: i32,
) -> Option<Vec<u8>> {
    let mut borrowed_string: *mut FcChar8 = ptr::null_mut();
    let lookup_outcome = unsafe {
        (library.FcPatternGetString)(
            pattern,
            property.as_ptr(),
            value_index,
            &raw mut borrowed_string,
        )
    };
    if lookup_outcome != FcResultMatch || borrowed_string.is_null() {
        return None;
    }
    Some(
        unsafe { CStr::from_ptr(borrowed_string.cast()) }
            .to_bytes()
            .to_vec(),
    )
}
