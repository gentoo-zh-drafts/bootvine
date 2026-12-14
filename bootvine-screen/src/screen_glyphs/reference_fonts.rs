use nf_icons::nf;
use unicode_names2_macros::named_char;

use super::{GlyphTier, Glyphs};

const MIDDLE_DOT: char = named_char!("MIDDLE DOT");
const MULTIPLICATION_SIGN: char = named_char!("MULTIPLICATION SIGN");
const ELLIPSIS: char = named_char!("HORIZONTAL ELLIPSIS");
const RIGHT_ARROW: char = named_char!("RIGHTWARDS ARROW");
const SUMMATION: char = named_char!("N-ARY SUMMATION");
const SQUARE_ROOT: char = named_char!("SQUARE ROOT");
const LIGHT_HORIZONTAL: char = named_char!("BOX DRAWINGS LIGHT HORIZONTAL");
const HEAVY_HORIZONTAL: char = named_char!("BOX DRAWINGS HEAVY HORIZONTAL");
const LIGHT_VERTICAL: char = named_char!("BOX DRAWINGS LIGHT VERTICAL");
const LIGHT_UP_AND_RIGHT: char = named_char!("BOX DRAWINGS LIGHT UP AND RIGHT");
const LIGHT_VERTICAL_AND_RIGHT: char = named_char!("BOX DRAWINGS LIGHT VERTICAL AND RIGHT");
const ARC_DOWN_AND_RIGHT: char = named_char!("BOX DRAWINGS LIGHT ARC DOWN AND RIGHT");
const ARC_DOWN_AND_LEFT: char = named_char!("BOX DRAWINGS LIGHT ARC DOWN AND LEFT");
const ARC_UP_AND_LEFT: char = named_char!("BOX DRAWINGS LIGHT ARC UP AND LEFT");
const ARC_UP_AND_RIGHT: char = named_char!("BOX DRAWINGS LIGHT ARC UP AND RIGHT");
const HEAVY_LEFT: char = named_char!("BOX DRAWINGS HEAVY LEFT");
const WHITE_CIRCLE: char = named_char!("WHITE CIRCLE");
const BLACK_CIRCLE: char = named_char!("BLACK CIRCLE");
const BLACK_SQUARE: char = named_char!("BLACK SQUARE");
const RIGHT_TRIANGLE: char = named_char!("BLACK RIGHT-POINTING TRIANGLE");
const POWERLINE_DIVIDERS: &[&str] = &[
    nf!("nf-pl-left_hard_divider"),
    nf!("nf-pl-left_soft_divider"),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct ReferenceFont {
    pub(crate) font_name: &'static str,
    named_symbols: &'static [char],
    nerd_glyphs: &'static [&'static str],
}

pub(crate) const LILEX: ReferenceFont = ReferenceFont {
    font_name: "Lilex",
    named_symbols: &[
        MIDDLE_DOT,
        MULTIPLICATION_SIGN,
        ELLIPSIS,
        RIGHT_ARROW,
        SUMMATION,
        SQUARE_ROOT,
        LIGHT_HORIZONTAL,
        HEAVY_HORIZONTAL,
        LIGHT_VERTICAL,
        LIGHT_UP_AND_RIGHT,
        LIGHT_VERTICAL_AND_RIGHT,
        ARC_DOWN_AND_RIGHT,
        ARC_DOWN_AND_LEFT,
        ARC_UP_AND_LEFT,
        ARC_UP_AND_RIGHT,
        HEAVY_LEFT,
        WHITE_CIRCLE,
        BLACK_CIRCLE,
    ],
    nerd_glyphs: POWERLINE_DIVIDERS,
};

pub(crate) const DEJAVU_SANS_MONO: ReferenceFont = ReferenceFont {
    font_name: "DejaVu Sans Mono",
    named_symbols: &[
        MIDDLE_DOT,
        MULTIPLICATION_SIGN,
        ELLIPSIS,
        RIGHT_ARROW,
        SUMMATION,
        SQUARE_ROOT,
        LIGHT_HORIZONTAL,
        HEAVY_HORIZONTAL,
        LIGHT_VERTICAL,
        LIGHT_UP_AND_RIGHT,
        LIGHT_VERTICAL_AND_RIGHT,
        ARC_DOWN_AND_RIGHT,
        ARC_DOWN_AND_LEFT,
        ARC_UP_AND_LEFT,
        ARC_UP_AND_RIGHT,
        HEAVY_LEFT,
        BLACK_SQUARE,
        RIGHT_TRIANGLE,
        WHITE_CIRCLE,
        BLACK_CIRCLE,
    ],
    nerd_glyphs: &[],
};

pub(crate) const JETBRAINS_MONO: ReferenceFont = ReferenceFont {
    font_name: "JetBrains Mono",
    named_symbols: &[
        MIDDLE_DOT,
        MULTIPLICATION_SIGN,
        ELLIPSIS,
        RIGHT_ARROW,
        SUMMATION,
        SQUARE_ROOT,
        LIGHT_HORIZONTAL,
        HEAVY_HORIZONTAL,
        LIGHT_VERTICAL,
        LIGHT_UP_AND_RIGHT,
        LIGHT_VERTICAL_AND_RIGHT,
        ARC_DOWN_AND_RIGHT,
        ARC_DOWN_AND_LEFT,
        ARC_UP_AND_LEFT,
        ARC_UP_AND_RIGHT,
        HEAVY_LEFT,
        BLACK_SQUARE,
        RIGHT_TRIANGLE,
        WHITE_CIRCLE,
        BLACK_CIRCLE,
    ],
    nerd_glyphs: POWERLINE_DIVIDERS,
};

pub(crate) const LAT2_TERMINUS16: ReferenceFont = ReferenceFont {
    font_name: "lat2-terminus16",
    named_symbols: &[
        MULTIPLICATION_SIGN,
        BLACK_SQUARE,
        BLACK_CIRCLE,
        RIGHT_TRIANGLE,
        MIDDLE_DOT,
        ELLIPSIS,
        LIGHT_VERTICAL,
        LIGHT_VERTICAL_AND_RIGHT,
        LIGHT_UP_AND_RIGHT,
        LIGHT_HORIZONTAL,
        HEAVY_HORIZONTAL,
        RIGHT_ARROW,
    ],
    nerd_glyphs: &[],
};

pub(crate) const TER_U32N: ReferenceFont = ReferenceFont {
    font_name: "ter-u32n",
    named_symbols: &[
        RIGHT_ARROW,
        SQUARE_ROOT,
        LIGHT_HORIZONTAL,
        LIGHT_VERTICAL,
        LIGHT_UP_AND_RIGHT,
        LIGHT_VERTICAL_AND_RIGHT,
        BLACK_SQUARE,
        RIGHT_TRIANGLE,
        WHITE_CIRCLE,
        MIDDLE_DOT,
    ],
    nerd_glyphs: &[],
};

pub(crate) const DEFAULT8X16: ReferenceFont = ReferenceFont {
    font_name: "default8x16",
    named_symbols: &[
        SQUARE_ROOT,
        BLACK_SQUARE,
        WHITE_CIRCLE,
        RIGHT_TRIANGLE,
        MIDDLE_DOT,
        LIGHT_VERTICAL,
        LIGHT_VERTICAL_AND_RIGHT,
        LIGHT_UP_AND_RIGHT,
        LIGHT_HORIZONTAL,
        RIGHT_ARROW,
    ],
    nerd_glyphs: &[],
};

pub(crate) const TER_V20N: ReferenceFont = ReferenceFont {
    font_name: "ter-v20n",
    named_symbols: &[
        SQUARE_ROOT,
        MULTIPLICATION_SIGN,
        LIGHT_HORIZONTAL,
        RIGHT_ARROW,
        LIGHT_VERTICAL,
        ELLIPSIS,
        LIGHT_VERTICAL_AND_RIGHT,
        LIGHT_UP_AND_RIGHT,
        BLACK_SQUARE,
        MIDDLE_DOT,
        RIGHT_TRIANGLE,
    ],
    nerd_glyphs: &[],
};

pub(crate) const ASCII_ONLY: ReferenceFont = ReferenceFont {
    font_name: "ASCII only",
    named_symbols: &[],
    nerd_glyphs: &[],
};

pub(crate) fn covered_by(font: ReferenceFont) -> impl Fn(char) -> bool {
    move |symbol| {
        symbol.is_ascii()
            || font.named_symbols.contains(&symbol)
            || font.nerd_glyphs.iter().any(|glyph| glyph.contains(symbol))
    }
}

struct ExpectedTier {
    font: ReferenceFont,
    tier: GlyphTier,
}

#[test]
fn each_reference_font_gets_the_richest_tier_it_fully_covers() {
    assert_eq!(Glyphs::fitting(|_| true).tier, GlyphTier::NerdFont);
    [
        ExpectedTier {
            font: LILEX,
            tier: GlyphTier::Unicode,
        },
        ExpectedTier {
            font: DEJAVU_SANS_MONO,
            tier: GlyphTier::Unicode,
        },
        ExpectedTier {
            font: JETBRAINS_MONO,
            tier: GlyphTier::Unicode,
        },
        ExpectedTier {
            font: LAT2_TERMINUS16,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font: TER_U32N,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font: TER_V20N,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font: DEFAULT8X16,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font: ASCII_ONLY,
            tier: GlyphTier::Ascii,
        },
    ]
    .into_iter()
    .for_each(|expected| {
        let picked = Glyphs::fitting(covered_by(expected.font));
        assert_eq!(picked.tier, expected.tier, "{}", expected.font.font_name);
        let uncovered: String = picked
            .drawn_symbols()
            .filter(|symbol| !covered_by(expected.font)(*symbol))
            .collect();
        assert!(
            uncovered.is_empty(),
            "{uncovered:?} in {}",
            expected.font.font_name
        );
    });
}
