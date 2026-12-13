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

#[test]
fn a_nerd_font_gets_the_nerd_font_tier() {
    assert_eq!(Glyphs::fitting(|_| true).tier, GlyphTier::NerdFont);
}

#[test]
fn truetype_fonts_without_nerd_glyphs_get_the_unicode_tier() {
    [LILEX, DEJAVU_SANS_MONO, JETBRAINS_MONO]
        .into_iter()
        .for_each(|font_symbols| {
            assert_eq!(
                Glyphs::fitting(covered_by(font_symbols)).tier,
                GlyphTier::Unicode,
                "{font_symbols}"
            );
        });
}

#[test]
fn kernel_console_fonts_get_the_code_page_tier() {
    [LAT2_TERMINUS16, TER_U32N, TER_V20N, DEFAULT8X16]
        .into_iter()
        .for_each(|font_symbols| {
            assert_eq!(
                Glyphs::fitting(covered_by(font_symbols)).tier,
                GlyphTier::CodePage,
                "{font_symbols}"
            );
        });
}

#[test]
fn an_ascii_font_gets_the_ascii_tier() {
    assert_eq!(
        Glyphs::fitting(|symbol| symbol.is_ascii()).tier,
        GlyphTier::Ascii
    );
}

#[test]
fn the_ascii_tier_draws_only_ascii() {
    assert!(
        Glyphs::fitting(|symbol| symbol.is_ascii())
            .drawn_symbols()
            .all(|symbol| symbol.is_ascii())
    );
}
