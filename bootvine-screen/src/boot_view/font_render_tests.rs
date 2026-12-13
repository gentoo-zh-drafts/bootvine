use std::time::Duration;

use super::screen_render_fixtures::{SCREEN, boot_in_progress};
use crate::{
    screen_components::screen_application::BootWatch,
    screen_glyphs::reference_fonts::{
        DEFAULT8X16, DEJAVU_SANS_MONO, JETBRAINS_MONO, LAT2_TERMINUS16, LILEX, TER_U32N, TER_V20N,
        covered_by,
    },
};

const DRAWN_AT: Duration = Duration::from_millis(12_420);

fn screen_in_font(covers: impl Fn(char) -> bool) -> Vec<String> {
    BootWatch::from(boot_in_progress())
        .on_console_with_font(covers)
        .screen_text(DRAWN_AT, SCREEN)
}

#[test]
fn every_drawn_character_is_in_the_font() {
    [
        LILEX,
        DEJAVU_SANS_MONO,
        JETBRAINS_MONO,
        LAT2_TERMINUS16,
        TER_U32N,
        TER_V20N,
        DEFAULT8X16,
        "",
    ]
    .into_iter()
    .for_each(|font_symbols| {
        let screen = screen_in_font(covered_by(font_symbols)).join("\n");
        let missing: String = screen
            .chars()
            .filter(|symbol| !covered_by(font_symbols)(*symbol))
            .collect();
        assert!(missing.is_empty(), "{missing:?} drawn in\n{screen}");
    });
}

#[test]
fn the_unicode_tier_draws_rounded_lines_and_round_stage_marks() {
    let lines = screen_in_font(covered_by(LILEX));
    let screen = lines.join("\n");
    assert!(lines[0].starts_with("ryzen │ NixOS 26.11"), "{screen}");
    assert!(lines[1].starts_with("╰─ Stage 2"), "{screen}");
    assert!(
        lines[2].starts_with("   ├─ ● multi-user.target"),
        "{screen}"
    );
    assert!(lines[6].starts_with("   ├─ ○ graphical.target"), "{screen}");
    assert!(lines[7].starts_with("   ╰─ [×] nvidia-powerd"), "{screen}");
    lines
        .iter()
        .find(|line| line.starts_with("╭─ Timeline"))
        .expect("╭─ Timeline");
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("→ docker"))
            .expect("→ docker")
            .ends_with('━'),
        "{screen}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("∑ → 2 running │ √ 2 done │ 3 waiting │ × 1 failed")
    );
}

#[test]
fn the_code_page_tier_draws_squares_and_plain_lines() {
    let lines = screen_in_font(covered_by(DEFAULT8X16));
    let screen = lines.join("\n");
    assert!(lines[1].starts_with("└─ Stage 2"), "{screen}");
    assert!(
        lines[2].starts_with("   ├─ ■ multi-user.target"),
        "{screen}"
    );
    assert!(lines[6].starts_with("   ├─ · graphical.target"), "{screen}");
    assert!(lines[7].starts_with("   └─ [x] nvidia-powerd"), "{screen}");
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("▶ docker"))
            .expect("▶ docker")
            .ends_with("■▶"),
        "{screen}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("+ 2 done  2 running  3 waiting  x 1 failed")
    );
}

#[test]
fn the_ascii_tier_draws_only_ascii() {
    let lines = screen_in_font(|symbol| symbol.is_ascii());
    let screen = lines.join("\n");
    assert!(screen.is_ascii(), "{screen}");
    assert!(lines[0].starts_with("ryzen | NixOS 26.11"), "{screen}");
    assert!(lines[1].starts_with("`- Stage 2"), "{screen}");
    assert!(lines[7].starts_with("   `- [x] nvidia-powerd"), "{screen}");
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("> docker"))
            .expect("> docker")
            .ends_with("#>"),
        "{screen}"
    );
}

#[test]
fn the_nerd_font_tier_draws_icons_and_nerd_marks() {
    let lines = screen_in_font(|_| true);
    let screen = lines.join("\n");
    assert!(lines[0].starts_with("\u{f108} ryzen"), "{screen}");
    assert!(lines[1].starts_with("╰─ Stage 2"), "{screen}");
    assert!(
        lines[2].starts_with("   ├─ \u{f111} multi-user.target"),
        "{screen}"
    );
    assert!(
        lines[7].starts_with("   ╰─ \u{f00d} nvidia-powerd"),
        "{screen}"
    );
}
