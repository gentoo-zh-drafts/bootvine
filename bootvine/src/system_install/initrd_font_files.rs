use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fmt::{self, Display, Formatter},
    fs, io,
    path::{Path, PathBuf},
};

use bootvine_screen::screen_settings::font_glyphs::{Glyphs, NerdIcons};
use clap::Args;
use fontconfig_sys::constants::{FC_WEIGHT_BOLD, FC_WEIGHT_REGULAR};

use crate::console_session::fontconfig_library::{
    FontProbeError, FontconfigLookup, LibraryLoadError, matched_font_file, open_fontconfig_library,
};

#[derive(Args)]
pub struct CopyFontFilesOptions {
    #[arg(help = "Font family as kmscon's font-name names it, such as 'Hack Nerd Font Mono'")]
    pub family: String,
    #[arg(help = "Directory to copy the regular and bold font files into")]
    pub output_directory: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopiedFontWeight {
    Regular,
    Bold,
}

impl Display for CopiedFontWeight {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Regular => "regular",
            Self::Bold => "bold",
        })
    }
}

impl CopiedFontWeight {
    const fn fontconfig_weight(self) -> i32 {
        match self {
            Self::Regular => FC_WEIGHT_REGULAR,
            Self::Bold => FC_WEIGHT_BOLD,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CopyFontFilesError {
    #[error("cannot load libfontconfig: {0}")]
    LibraryUnloadable(#[from] LibraryLoadError),
    #[error("no libfontconfig in the library search path")]
    LibraryAbsent,
    #[error("cannot match a {font_weight} font: {source}")]
    FontUnmatched {
        font_weight: CopiedFontWeight,
        source: FontProbeError,
    },
    #[error(
        "the font family matches no installed family; fontconfig picked {}",
        matched_families.join(", ")
    )]
    FamilyMissing { matched_families: Vec<String> },
    #[error("cannot create {}: {source}", path.display())]
    OutputUncreatable { path: PathBuf, source: io::Error },
    #[error("the matched font path {} names no file", path.display())]
    FontPathUnnamed { path: PathBuf },
    #[error("cannot copy {} to {}: {source}", from.display(), to.display())]
    FileUncopyable {
        from: PathBuf,
        to: PathBuf,
        source: io::Error,
    },
}

const GENERIC_MONOSPACE_FAMILY: &str = "monospace";

pub fn copy_font_files(options: &CopyFontFilesOptions) -> Result<(), CopyFontFilesError> {
    fs::create_dir_all(&options.output_directory).map_err(|source| {
        CopyFontFilesError::OutputUncreatable {
            path: options.output_directory.clone(),
            source,
        }
    })?;
    let FontconfigLookup::Loaded(library) = open_fontconfig_library()? else {
        return Err(CopyFontFilesError::LibraryAbsent);
    };
    let mut copied_font_files = BTreeSet::new();
    [CopiedFontWeight::Regular, CopiedFontWeight::Bold]
        .into_iter()
        .try_for_each(|font_weight| {
            let matched_font = matched_font_file(
                &library,
                OsStr::new(&options.family),
                font_weight.fontconfig_weight(),
            )
            .map_err(|source| CopyFontFilesError::FontUnmatched {
                font_weight,
                source,
            })?;
            if options.family != GENERIC_MONOSPACE_FAMILY {
                if !matched_font
                    .families
                    .iter()
                    .any(|matched_family| matched_family.eq_ignore_ascii_case(&options.family))
                {
                    return Err(CopyFontFilesError::FamilyMissing {
                        matched_families: matched_font.families,
                    });
                }
                if font_weight == CopiedFontWeight::Regular
                    && Glyphs::fitting(|symbol| matched_font.coverage.contains(symbol)).icons
                        == NerdIcons::Missing
                {
                    eprintln!(
                        "warning: font family '{}' ({}) has no Nerd Font glyphs: bootvine draws \
                         no icons and a | / - \\ spinner; a Nerd Font family such as '{} Nerd \
                         Font Mono' adds them",
                        options.family,
                        matched_font.file.display(),
                        options.family
                    );
                }
            }
            if copied_font_files.insert(matched_font.file.clone()) {
                copy_into_directory(&matched_font.file, &options.output_directory)?;
            }
            Ok(())
        })
}

fn copy_into_directory(
    font_file: &Path,
    output_directory: &Path,
) -> Result<(), CopyFontFilesError> {
    let Some(font_file_name) = font_file.file_name() else {
        return Err(CopyFontFilesError::FontPathUnnamed {
            path: font_file.to_path_buf(),
        });
    };
    let destination = output_directory.join(font_file_name);
    fs::copy(font_file, &destination)
        .map(drop)
        .map_err(|source| CopyFontFilesError::FileUncopyable {
            from: font_file.to_path_buf(),
            to: destination,
            source,
        })
}
