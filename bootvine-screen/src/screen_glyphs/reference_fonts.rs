use super::{GlyphTier, Glyphs};

pub(crate) const LILEX: &str = "·×…→∑√─━│└├╭╮╯╰╸○●\u{e0b0}\u{e0b1}";
pub(crate) const DEJAVU_SANS_MONO: &str = "·×…→∑√─━│└├╭╮╯╰╸■▶○●";
pub(crate) const JETBRAINS_MONO: &str = "·×…→∑√─━│└├╭╮╯╰╸■▶○●\u{e0b0}\u{e0b1}";
pub(crate) const LAT2_TERMINUS16: &str = "×■●▶·•…│├└─━█▒░↑↓←→≥";
pub(crate) const TER_U32N: &str =
    "•‼←↑→↓↔↕↨√∟≈≤≥⌂⌠⌡─│┌┐└┘├┤┬┴┼═║╒╔╗╘╙╚╛╝╞╟╠╡╣╦╧╨╩╪╬▀▄█▌▐░▒▓■▬▲▶►▼◀◄◆○◘◙☺☻☼♀♂♠♣♥♦♪♫♬·";
pub(crate) const DEFAULT8X16: &str = "√■○►▶·•│├└─▌▐█▓▒░▀▄↑↓←→≥";
pub(crate) const TER_V20N: &str = "√×─→│…├└■·▶┌┐┘◆►";

pub(crate) fn covered_by(font_symbols: &'static str) -> impl Fn(char) -> bool {
    move |symbol| symbol.is_ascii() || font_symbols.contains(symbol)
}

struct ExpectedTier {
    font_symbols: &'static str,
    tier: GlyphTier,
}

#[test]
fn each_reference_font_gets_the_richest_tier_it_fully_covers() {
    assert_eq!(Glyphs::fitting(|_| true).tier, GlyphTier::NerdFont);
    [
        ExpectedTier {
            font_symbols: LILEX,
            tier: GlyphTier::Unicode,
        },
        ExpectedTier {
            font_symbols: DEJAVU_SANS_MONO,
            tier: GlyphTier::Unicode,
        },
        ExpectedTier {
            font_symbols: JETBRAINS_MONO,
            tier: GlyphTier::Unicode,
        },
        ExpectedTier {
            font_symbols: LAT2_TERMINUS16,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font_symbols: TER_U32N,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font_symbols: TER_V20N,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font_symbols: DEFAULT8X16,
            tier: GlyphTier::CodePage,
        },
        ExpectedTier {
            font_symbols: "",
            tier: GlyphTier::Ascii,
        },
    ]
    .into_iter()
    .for_each(|expected| {
        let picked = Glyphs::fitting(covered_by(expected.font_symbols));
        assert_eq!(picked.tier, expected.tier, "{}", expected.font_symbols);
        let uncovered: String = picked
            .drawn_symbols()
            .filter(|symbol| !covered_by(expected.font_symbols)(*symbol))
            .collect();
        assert!(
            uncovered.is_empty(),
            "{uncovered:?} in {}",
            expected.font_symbols
        );
    });
}
