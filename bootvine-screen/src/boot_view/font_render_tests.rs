use std::time::Duration;

use nf_icons::nf;
use ratatui_core::layout::Size;

use super::screen_render_fixtures::{
    LINE_FEED, PROMPT_SHOWN_AT, SCREEN, boot_in_progress, chain_boot, cryptsetup_request,
    explained_nvidia_failure,
};
use crate::{
    boot_model::{BootJobs, JobResult, Phase, RunEnding},
    boot_test_fixtures::{nested_boot_sample, queue_unit, queued_boot, test_vocabulary, waiting},
    screen_components::{
        passphrase_input::KeyPress,
        password_request::RequestHint,
        screen_application::{BootWatch, Message},
    },
    screen_glyphs::reference_fonts::{
        ASCII_ONLY, DEFAULT8X16, DEJAVU_SANS_MONO, JETBRAINS_MONO, LAT2_TERMINUS16, LILEX,
        TER_U32N, TER_V20N, covered_by,
    },
};

const DRAWN_AT: Duration = Duration::from_millis(12_420);

fn screen_in_font(covers: impl Fn(char) -> bool) -> Vec<String> {
    BootWatch::from(boot_in_progress())
        .on_console_with_font(covers)
        .screen_text(DRAWN_AT, SCREEN)
}

struct ScreenScene {
    boot_watch: fn() -> BootWatch,
    drawn_at: Duration,
    size: Size,
}

fn asking_for_a_passphrase() -> BootWatch {
    let mut model = BootWatch::from(boot_in_progress());
    model.received(
        [Message::PasswordRequestsListed(vec![cryptsetup_request(
            RequestHint::Hidden,
        )])],
        PROMPT_SHOWN_AT,
    );
    model.received(
        "abc"
            .chars()
            .map(KeyPress::Character)
            .map(Message::KeyPressed),
        PROMPT_SHOWN_AT,
    );
    model
}

fn stage_two_after_the_initrd() -> BootWatch {
    let mut state = queued_boot(
        Phase::Initrd,
        Duration::ZERO,
        [waiting("initrd.target", &[])],
    );
    state.finish_job(1, JobResult::Done, Duration::from_secs(6));
    state.switch_root(Duration::from_millis(7200));
    state.set_root("graphical.target".to_owned());
    queue_unit(
        &mut state,
        2,
        waiting("graphical.target", &[]),
        Duration::from_millis(7300),
    );
    BootWatch::from(state)
}

fn shutdown_handing_over() -> BootWatch {
    let mut state = BootJobs::new(Phase::Shutdown, &test_vocabulary());
    state.origin = Duration::from_secs(20);
    state.run_ending = RunEnding::ManagerExited {
        at: Duration::from_millis(24_200),
    };
    BootWatch::from(state)
}

const SCREEN_SCENES: [ScreenScene; 8] = [
    ScreenScene {
        boot_watch: || BootWatch::from(boot_in_progress()),
        drawn_at: DRAWN_AT,
        size: SCREEN,
    },
    ScreenScene {
        boot_watch: asking_for_a_passphrase,
        drawn_at: PROMPT_SHOWN_AT,
        size: SCREEN,
    },
    ScreenScene {
        boot_watch: || BootWatch::from(explained_nvidia_failure()),
        drawn_at: PROMPT_SHOWN_AT,
        size: Size::new(110, 30),
    },
    ScreenScene {
        boot_watch: || BootWatch::from(explained_nvidia_failure()),
        drawn_at: PROMPT_SHOWN_AT,
        size: Size::new(30, 30),
    },
    ScreenScene {
        boot_watch: || BootWatch::from(chain_boot()),
        drawn_at: Duration::from_secs(3),
        size: SCREEN,
    },
    ScreenScene {
        boot_watch: || BootWatch::from(nested_boot_sample()),
        drawn_at: Duration::from_secs(2),
        size: Size::new(80, 8),
    },
    ScreenScene {
        boot_watch: stage_two_after_the_initrd,
        drawn_at: Duration::from_millis(17_300),
        size: SCREEN,
    },
    ScreenScene {
        boot_watch: shutdown_handing_over,
        drawn_at: Duration::from_secs(30),
        size: SCREEN,
    },
];

#[test]
fn every_screen_scene_draws_only_what_each_font_covers() {
    [
        LILEX,
        DEJAVU_SANS_MONO,
        JETBRAINS_MONO,
        LAT2_TERMINUS16,
        TER_U32N,
        TER_V20N,
        DEFAULT8X16,
        ASCII_ONLY,
    ]
    .into_iter()
    .for_each(|font| {
        SCREEN_SCENES.iter().for_each(|scene| {
            let screen = (scene.boot_watch)()
                .on_console_with_font(covered_by(font))
                .screen_text(scene.drawn_at, scene.size)
                .join(LINE_FEED);
            let missing: String = screen
                .chars()
                .filter(|symbol| !covered_by(font)(*symbol))
                .collect();
            assert!(
                missing.is_empty(),
                "{missing:?} drawn in{LINE_FEED}{screen}"
            );
        });
    });
}

#[test]
fn the_unicode_tier_draws_rounded_lines_and_round_stage_marks() {
    let lines = screen_in_font(covered_by(LILEX));
    let screen = lines.join(LINE_FEED);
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
    let screen = lines.join(LINE_FEED);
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
    let screen = lines.join(LINE_FEED);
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
    let screen = lines.join(LINE_FEED);
    assert!(
        lines[0].starts_with(concat!(
            " ",
            nf!("nf-fa-desktop"),
            " ryzen ",
            nf!("nf-pl-left_hard_divider")
        )),
        "{screen}"
    );
    assert!(lines[1].starts_with("╰─ Stage 2"), "{screen}");
    assert!(
        lines[2].starts_with(concat!("   ├─ ", nf!("nf-fa-circle"), " multi-user.target")),
        "{screen}"
    );
    assert!(
        lines[7].starts_with(concat!("   ╰─ ", nf!("nf-fa-xmark"), " nvidia-powerd")),
        "{screen}"
    );
}
