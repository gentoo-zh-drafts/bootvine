use std::time::Duration;

use super::screen_render_fixtures::{SCREEN, boot_in_progress};
use crate::screen_components::screen_application::BootWatch;

const LAT2_TERMINUS16: &str = "×■●▶·•…│├└─━█▒░↑↓←→≥";
const TER_U32N: &str =
    "•‼←↑→↓↔↕↨√∟≈≤≥⌂⌠⌡─│┌┐└┘├┤┬┴┼═║╒╔╗╘╙╚╛╝╞╟╠╡╣╦╧╨╩╪╬▀▄█▌▐░▒▓■▬▲▶►▼◀◄◆○◘◙☺☻☼♀♂♠♣♥♦♪♫♬·";
const DEFAULT8X16: &str = "√■○►▶·•│├└─▌▐█▓▒░▀▄↑↓←→≥";
const TEXT_FONT_WITHOUT_SHAPES: &str = "√×…│├└─█▏▎▍▌▋▊▉";
const FIRST_PRIVATE_USE: char = '\u{e000}';

const DRAWN_AT: Duration = Duration::from_millis(12_420);

#[test]
fn a_font_without_the_square_root_marks_done_units_with_a_plus() {
    let lines = BootWatch::from(boot_in_progress())
        .on_console_with_font(|symbol| symbol.is_ascii() || LAT2_TERMINUS16.contains(symbol))
        .screen_text(DRAWN_AT, SCREEN);
    let screen = lines.join("\n");
    assert!(
        lines[2].starts_with("   ├─ * multi-user.target"),
        "{screen}"
    );
    assert!(lines[6].starts_with("   ├─ o graphical.target"), "{screen}");
    assert!(lines[7].starts_with("   └─ [×] nvidia-powerd"), "{screen}");
    lines
        .iter()
        .find(|line| line.starts_with("+ sysinit.target (2 units)"))
        .expect("+ sysinit.target (2 units)");
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("▶ docker"))
            .expect("▶ docker")
            .ends_with('▶'),
        "{screen}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("+ 2 done  2 running  3 waiting  × 1 failed")
    );
}

#[test]
fn the_kernel_font_falls_back_to_an_x_for_failures() {
    let lines = BootWatch::from(boot_in_progress())
        .on_console_with_font(|symbol| symbol.is_ascii() || DEFAULT8X16.contains(symbol))
        .screen_text(DRAWN_AT, SCREEN);
    let screen = lines.join("\n");
    assert!(lines[7].starts_with("   └─ [x] nvidia-powerd"), "{screen}");
    lines
        .iter()
        .find(|line| line.starts_with("√ sysinit.target (2 units)"))
        .expect("√ sysinit.target (2 units)");
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("► docker"))
            .expect("► docker")
            .ends_with('█'),
        "{screen}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("√ 2 done  2 running  3 waiting  x 1 failed")
    );
}

#[test]
fn terminus_code_page_fonts_keep_diamond_stages() {
    let lines = BootWatch::from(boot_in_progress())
        .on_console_with_font(|symbol| symbol.is_ascii() || TER_U32N.contains(symbol))
        .screen_text(DRAWN_AT, SCREEN);
    let screen = lines.join("\n");
    assert!(
        lines[2].starts_with("   ├─ ◆ multi-user.target"),
        "{screen}"
    );
    assert!(lines[6].starts_with("   ├─ ○ graphical.target"), "{screen}");
}

#[test]
fn a_text_font_without_geometric_shapes_draws_ascii_marks_and_bars() {
    let lines = BootWatch::from(boot_in_progress())
        .on_console_with_font(|symbol| {
            symbol.is_ascii() || TEXT_FONT_WITHOUT_SHAPES.contains(symbol)
        })
        .screen_text(DRAWN_AT, SCREEN);
    let screen = lines.join("\n");
    assert!(
        lines[2].starts_with("   ├─ * multi-user.target"),
        "{screen}"
    );
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("√ sysinit.target (2 units)"))
            .expect("√ sysinit.target (2 units)")
            .ends_with("####"),
        "{screen}"
    );
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("> docker"))
            .expect("> docker")
            .contains("....█"),
        "{screen}"
    );
}

#[test]
fn an_ascii_font_divides_the_header_with_bars() {
    let lines = BootWatch::from(boot_in_progress())
        .on_console_with_font(|symbol| symbol.is_ascii())
        .screen_text(DRAWN_AT, SCREEN);
    let screen = lines.join("\n");
    assert!(
        lines[0].starts_with("ryzen | NixOS 26.11 | generation 2771 | Linux 7.2.9"),
        "{screen}"
    );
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
fn a_font_without_arcs_draws_heavy_tree_lines() {
    let lines = BootWatch::from(boot_in_progress())
        .on_console_with_font(|symbol| symbol != '╰')
        .screen_text(DRAWN_AT, SCREEN);
    let screen = lines.join("\n");
    assert!(lines[1].starts_with("┗━ Stage 2"), "{screen}");
    assert!(lines[2].starts_with("   ┣━ "), "{screen}");
}

#[test]
fn full_unicode_without_nerd_icons_gets_rounded_lines_and_bare_marks() {
    let lines = BootWatch::from(boot_in_progress())
        .on_console_with_font(|symbol| symbol < FIRST_PRIVATE_USE)
        .screen_text(DRAWN_AT, SCREEN);
    let screen = lines.join("\n");
    assert!(lines[1].starts_with("╰─ Stage 2"), "{screen}");
    assert!(
        lines[2].starts_with("   ├─ ◆ multi-user.target"),
        "{screen}"
    );
    assert!(lines[5].starts_with("   │  ╰─ ⏸ web"), "{screen}");
    assert!(lines[7].starts_with("   ╰─ × nvidia-powerd"), "{screen}");
    lines
        .iter()
        .find(|line| line.starts_with("╭─ Timeline"))
        .expect("╭─ Timeline");
    assert!(
        lines
            .iter()
            .find(|line| line.starts_with("√ sysinit.target (2 units)"))
            .expect("√ sysinit.target (2 units)")
            .ends_with('━'),
        "{screen}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("∑ ► 2 running │ √ 2 done │ ⏸ 3 waiting │ × 1 failed")
    );
}
