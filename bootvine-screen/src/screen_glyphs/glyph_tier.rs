use super::{
    glyph_set::Glyphs,
    tier_glyph_sets::{ASCII_GLYPHS, CODE_PAGE_GLYPHS, NERD_FONT_GLYPHS, UNICODE_GLYPHS},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphTier {
    NerdFont,
    Unicode,
    CodePage,
    Ascii,
}

impl Glyphs {
    pub fn fitting(covers: impl Fn(char) -> bool) -> Self {
        [NERD_FONT_GLYPHS, UNICODE_GLYPHS, CODE_PAGE_GLYPHS]
            .into_iter()
            .find(|tier_glyphs| tier_glyphs.drawn_symbols().all(&covers))
            .unwrap_or(ASCII_GLYPHS)
    }
}

impl Default for Glyphs {
    fn default() -> Self {
        UNICODE_GLYPHS
    }
}
