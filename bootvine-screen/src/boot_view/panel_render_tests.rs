use std::{path::PathBuf, rc::Rc, time::Duration};

use ratatui_core::{
    layout::{Position, Size},
    style::Color,
};

use super::screen_render_fixtures::{SCREEN, boot_in_progress};
use crate::{
    boot_model::{
        ActiveState, Activity, BootChange, BootJobs, FailureCause, JobKind, JobResult,
        JournalExcerpt, Phase, RunEnding, TimeLimit, TransitionTime, UnitTimeouts,
    },
    boot_test_fixtures::{
        HANDOFF_UNIT, activating, facts, nested_boot_sample, queue_unit, queued_boot, running,
        test_vocabulary, waiting,
    },
    boot_view::console_palette::{ConsoleLook, ConsolePalette},
    screen_components::{
        passphrase_input::KeyPress,
        password_request::{
            PasswordRequest, PromptAsker, PromptDeadline, RequestHint, TypingDisplay,
        },
        prompt::PromptMessage,
        screen_application::{BootWatch, Message},
    },
    screen_settings::{
        base16_scheme::{Base16Scheme, Base16Slot},
        color_scheme::ColorSettings,
        font_glyphs::Glyphs,
        semantic_palette::SemanticPalette,
    },
};

const CRYPTSETUP_MESSAGE: &str =
    "Please enter passphrase for disk Samsung SSD 980 PRO 1TB (cryptroot):";

#[test]
fn the_stage_says_when_the_manager_has_not_answered_yet() {
    let mut model = BootWatch::from(BootJobs::new(Phase::Host, &test_vocabulary()));
    let lines = model.screen_text(Duration::from_millis(500), SCREEN);
    assert!(
        lines[1].contains("Stage 2") && lines[1].contains("waiting for the system manager"),
        "{}",
        lines.join("\n")
    );
    model
        .boot_screen
        .boot_jobs
        .set_root("graphical.target".to_owned());
    let lines = model.screen_text(Duration::from_millis(500), SCREEN);
    assert!(
        lines.iter().all(|line| !line.contains("system manager")),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn a_nerd_font_on_a_truecolor_terminal_gets_the_rich_look() {
    let mut model = BootWatch::from(boot_in_progress());
    model.console_claim.console_look = ConsoleLook {
        glyph_table: Rc::new(Glyphs::fitting(|_| true)),
        console_palette: ConsolePalette::TrueColorTerminal,
    };
    let buffer = model.drawn(Duration::from_millis(12_400), SCREEN);
    let lines = model.screen_text(Duration::from_millis(12_400), SCREEN);
    let screen = lines.join("\n");
    assert!(
        lines[0].starts_with(" \u{f108} ryzen \u{e0b0} \u{f313} NixOS 26.11 \u{e0b0}"),
        "{screen}"
    );
    assert_eq!(
        buffer[(1, 0)].bg,
        ColorSettings::default()
            .resolved(ConsolePalette::TrueColorTerminal)
            .header
            .host_background
    );
    assert!(lines.iter().any(|line| line.contains("╰─ ")), "{screen}");
    assert!(
        lines.iter().any(|line| line.contains("\u{f04c} web")),
        "{screen}"
    );
    assert!(
        lines.iter().any(|line| line.starts_with("╭─ Timeline")),
        "{screen}"
    );
    assert!(lines.iter().any(|line| line.contains("━━━")), "{screen}");
    let footer = lines.last().expect("the screen has a footer");
    assert!(
        footer.starts_with("∑ \u{f04b} 2 running \u{e0b1} \u{f00c} 2 done"),
        "{screen}"
    );
    assert!(lines.iter().all(|line| !line.contains(" · ")), "{screen}");
}

#[test]
fn tree_on_top_timeline_below() {
    let lines =
        BootWatch::from(boot_in_progress()).screen_text(Duration::from_millis(12_400), SCREEN);
    let screen = lines.join("\n");
    assert_eq!(
        lines[0], "ryzen │ NixOS 26.11 │ generation 2771 │ Linux 7.2.9",
        "{screen}"
    );
    assert!(lines[1].starts_with("└─ Stage 2  12.4s"), "{screen}");
    assert!(lines[1].ends_with("Running"), "{screen}");
    assert!(
        lines[2].starts_with("   ├─ ◆ multi-user.target"),
        "{screen}"
    );
    assert!(
        lines[3].starts_with("   │  ├─ [|] systemd-rfkill"),
        "{screen}"
    );
    assert!(lines[4].starts_with("   │  ├─ [|] docker"), "{screen}");
    assert!(lines[5].starts_with("   │  └─ [ ] web"), "{screen}");
    assert!(lines[6].starts_with("   ├─ ◇ graphical.target"), "{screen}");
    assert!(lines[7].starts_with("   └─ [×] nvidia-powerd"), "{screen}");
    let timeline = lines
        .iter()
        .position(|line| line.contains(" Timeline "))
        .expect("timeline panel");
    assert!(
        lines[timeline + 1].starts_with(&format!("{:29}Kernel", "")),
        "{screen}"
    );
    assert!(
        lines[timeline + 2].starts_with("√ sysinit.target (2 units)"),
        "{screen}"
    );
    assert!(lines[timeline + 3].starts_with("√ udev-settle"), "{screen}");
    assert!(lines[timeline + 3].contains('■'), "{screen}");
    assert!(
        lines[timeline + 4].starts_with("► systemd-rfkill"),
        "{screen}"
    );
    assert!(
        lines[timeline + 4].contains("·█")
            && lines[timeline + 4].ends_with(['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█']),
        "{screen}"
    );
    assert!(lines[timeline + 5].starts_with("► docker"), "{screen}");
    assert!(
        lines[timeline..].iter().all(|line| !line.contains(" web")),
        "{screen}"
    );
    assert!(!screen.contains("root switch"), "{screen}");
    assert!(
        lines[23].starts_with("√ 2 done  2 running  3 waiting  × 1 failed"),
        "{screen}"
    );
}

const PROMPT_SHOWN_AT: Duration = Duration::from_millis(12_400);
const REQUEST_FILE: &str = "/run/systemd/ask-password/ask.cryptroot";

fn cryptsetup_request(hint: RequestHint) -> PasswordRequest {
    PasswordRequest {
        file: PathBuf::from(REQUEST_FILE),
        message: CRYPTSETUP_MESSAGE.to_owned(),
        socket: PathBuf::from("/run/systemd/ask-password/sck.cryptroot"),
        typing_display: TypingDisplay::Masked,
        not_after: PromptDeadline::Never,
        asker: PromptAsker::Process(1),
        hint,
    }
}

#[test]
fn password_prompt_floats_over_a_dimmed_view() {
    let mut model = BootWatch::from(boot_in_progress());
    model.received(
        [Message::PasswordRequestsListed(vec![cryptsetup_request(
            RequestHint::Hidden,
        )])],
        PROMPT_SHOWN_AT,
    );
    model.received(
        ("abc".chars().map(KeyPress::Character)).map(Message::KeyPressed),
        PROMPT_SHOWN_AT,
    );
    let buffer = model.drawn(PROMPT_SHOWN_AT, SCREEN);
    let lines = model.screen_text(PROMPT_SHOWN_AT, SCREEN);
    let screen = lines.join("\n");
    let title_row = lines
        .iter()
        .position(|line| line.contains("┌ Password "))
        .unwrap_or_else(|| panic!("{screen}"));
    assert!(lines[title_row].starts_with(' '), "{screen}");
    assert!(
        lines[title_row + 1].contains(&format!("│  {CRYPTSETUP_MESSAGE}")),
        "{screen}"
    );
    assert!(lines[title_row + 3].contains("│  > ***_"), "{screen}");
    assert!(lines[title_row + 4].contains("Enter unlock"), "{screen}");
    assert!(
        lines[23].starts_with("√ 2 done  2 running  3 waiting  × 1 failed"),
        "{screen}"
    );
    let colors = ColorSettings::default().resolved(ConsolePalette::Terminal);
    assert_eq!(
        buffer[Position::ORIGIN].fg,
        colors.password.backdrop,
        "{screen}"
    );
    let corner = buffer
        .content
        .iter()
        .find(|cell| cell.symbol() == "┌")
        .unwrap_or_else(|| panic!("{screen}"));
    assert_eq!(corner.fg, colors.password.frame, "{screen}");
}

#[test]
fn a_q_typed_into_the_prompt_is_part_of_the_passphrase() {
    let mut model = BootWatch::from(boot_in_progress());
    model.received(
        [Message::PasswordRequestsListed(vec![cryptsetup_request(
            RequestHint::Hidden,
        )])],
        PROMPT_SHOWN_AT,
    );
    model.received(
        ("quit".chars().map(KeyPress::Character)).map(Message::KeyPressed),
        PROMPT_SHOWN_AT,
    );
    let lines = model.screen_text(PROMPT_SHOWN_AT, SCREEN);
    assert!(
        lines.iter().any(|line| line.contains("│  > ****_")),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn answered_password_prompt_shows_it_is_checking() {
    let mut model = BootWatch::from(boot_in_progress());
    model.received(
        [Message::PasswordRequestsListed(vec![cryptsetup_request(
            RequestHint::Hidden,
        )])],
        PROMPT_SHOWN_AT,
    );
    model.received(
        ("secret"
            .chars()
            .map(KeyPress::Character)
            .chain([KeyPress::Enter]))
        .map(Message::KeyPressed),
        PROMPT_SHOWN_AT,
    );
    let sent = model.screen_text(PROMPT_SHOWN_AT, SCREEN);
    assert!(
        sent.iter().any(|line| line.contains("│  Checking…")),
        "{}",
        sent.join("\n")
    );
    model.received(
        [Message::Prompt(PromptMessage::AnswerUndelivered(
            PathBuf::from(REQUEST_FILE),
        ))],
        PROMPT_SHOWN_AT,
    );
    let undelivered = model.screen_text(PROMPT_SHOWN_AT, SCREEN);
    assert!(
        undelivered.iter().any(|line| line.contains("│  > _")),
        "{}",
        undelivered.join("\n")
    );
}

#[test]
fn a_rejected_passphrase_is_called_out_under_the_hint_and_can_be_typed_again() {
    let mut model = BootWatch::from(boot_in_progress());
    model.received(
        [Message::PasswordRequestsListed(vec![cryptsetup_request(
            RequestHint::Shown("This demo unlocks with the passphrase \"demo\"".to_owned()),
        )])],
        PROMPT_SHOWN_AT,
    );
    model.received(
        ("wrong"
            .chars()
            .map(KeyPress::Character)
            .chain([KeyPress::Enter]))
        .map(Message::KeyPressed),
        PROMPT_SHOWN_AT,
    );
    model.received(
        [Message::Prompt(PromptMessage::AnswerRejected(
            PathBuf::from(REQUEST_FILE),
        ))],
        PROMPT_SHOWN_AT,
    );
    let buffer = model.drawn(PROMPT_SHOWN_AT, SCREEN);
    let lines = model.screen_text(PROMPT_SHOWN_AT, SCREEN);
    let screen = lines.join("\n");
    let message_row = lines
        .iter()
        .position(|line| line.contains(CRYPTSETUP_MESSAGE))
        .unwrap_or_else(|| panic!("{screen}"));
    assert!(
        lines[message_row + 1].contains("│  This demo unlocks with the passphrase \"demo\""),
        "{screen}"
    );
    assert!(
        lines[message_row + 3].contains("│  Wrong passphrase, try again"),
        "{screen}"
    );
    assert!(lines[message_row + 4].contains("│  > _"), "{screen}");
    let rejection_row = u16::try_from(message_row + 3).expect("row fits the screen");
    let warning = (0..buffer.area.width)
        .map(|column| &buffer[(column, rejection_row)])
        .find(|cell| cell.symbol() == "W")
        .unwrap_or_else(|| panic!("{screen}"));
    assert_eq!(
        warning.fg,
        ColorSettings::default()
            .resolved(ConsolePalette::Terminal)
            .password
            .rejected,
        "{screen}"
    );
    model.received(
        ("demo".chars().map(KeyPress::Character)).map(Message::KeyPressed),
        PROMPT_SHOWN_AT,
    );
    let retyped = model.screen_text(PROMPT_SHOWN_AT, SCREEN);
    assert!(
        retyped.iter().any(|line| line.contains("│  > ****_")),
        "{}",
        retyped.join("\n")
    );
}

#[test]
fn sub_second_runs_stay_off_the_timeline() {
    let mut state = boot_in_progress();
    queue_unit(
        &mut state,
        20,
        running("blink.service", &[], Duration::from_secs(4)),
        Duration::from_secs(4),
    );
    state.finish_job(20, JobResult::Done, Duration::from_millis(4400));
    let lines = BootWatch::from(state).screen_text(Duration::from_millis(12_400), SCREEN);
    assert!(
        lines.iter().all(|line| !line.contains("blink")),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn long_timeline_labels_end_in_an_ellipsis() {
    let mut state = boot_in_progress();
    queue_unit(
        &mut state,
        30,
        running("sys-kernel-config.mount", &[], Duration::from_secs(2))
            .described("Kernel Configuration File System"),
        Duration::from_secs(2),
    );
    state.finish_job(30, JobResult::Done, Duration::from_secs(4));
    let lines = BootWatch::from(state).screen_text(Duration::from_millis(12_400), SCREEN);
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("√ Kernel Configuration File…")),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn narrow_screens_drop_the_timeline() {
    let lines = BootWatch::from(boot_in_progress())
        .screen_text(Duration::from_millis(12_400), Size::new(37, 24));
    assert!(
        lines.iter().all(|line| !line.contains('■')),
        "{}",
        lines.join("\n")
    );
    assert!(lines[3].contains("systemd-rfkill"), "{}", lines.join("\n"));
}

#[test]
fn finished_stages_collapse_into_a_summary_rule() {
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
    let lines = BootWatch::from(state).screen_text(Duration::from_millis(17_300), SCREEN);
    let screen = lines.join("\n");
    assert!(lines[0].ends_with("17.3s"), "{screen}");
    assert!(
        lines[1].starts_with("├─ Initrd   ■ done in 7.2s │ 1 unit"),
        "{screen}"
    );
    assert!(lines[2].starts_with("└─ Stage 2  10.1s"), "{screen}");
    assert!(lines[3].starts_with("   └─ ◆ graphical.target"), "{screen}");
    let timeline = lines
        .iter()
        .position(|line| line.contains(" Timeline "))
        .expect("timeline panel");
    let initrd_bar = &lines[timeline + 2];
    assert!(initrd_bar.starts_with("√ Initrd (1 unit)"), "{screen}");
    assert!(initrd_bar.ends_with("■│"), "{screen}");
}

#[test]
fn completion_without_a_display_manager_hands_back_the_console() {
    let mut state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [waiting("graphical.target", &[])],
    );
    state.finish_job(1, JobResult::Done, Duration::from_secs(9));
    let lines = BootWatch::from(state).screen_text(Duration::from_millis(9500), SCREEN);
    assert!(
        lines[1].starts_with("└─ ■ Boot finished in 9.5s │ handing over to the console"),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn completion_names_the_display_manager_that_started() {
    let mut state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [waiting("graphical.target", &[])],
    );
    queue_unit(
        &mut state,
        2,
        waiting(HANDOFF_UNIT, &[]),
        Duration::from_millis(500),
    );
    state.update_activity(
        HANDOFF_UNIT,
        Activity {
            state: ActiveState::Active,
            ..Activity::default()
        },
    );
    state.finish_job(1, JobResult::Done, Duration::from_secs(9));
    let lines = BootWatch::from(state).screen_text(Duration::from_millis(9500), SCREEN);
    assert!(
        lines[1]
            .starts_with("└─ ■ Boot finished in 9.5s │ handing over to display-manager.service"),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn shutdown_in_progress_names_its_stage() {
    let mut state = queued_boot(
        Phase::Shutdown,
        Duration::from_secs(20),
        [waiting("poweroff.target", &[])],
    );
    state.origin = Duration::from_secs(20);
    let lines = BootWatch::from(state).screen_text(Duration::from_millis(21_500), SCREEN);
    assert!(
        lines[1].starts_with("└─ Shutdown 1.5s") && lines[1].ends_with("Running"),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn shutdown_announces_the_handover_once_the_manager_exits() {
    let mut state = BootJobs::new(Phase::Shutdown, &test_vocabulary());
    state.origin = Duration::from_secs(20);
    state.run_ending = RunEnding::ManagerExited {
        at: Duration::from_millis(24_200),
    };
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(30), SCREEN);
    assert!(
        lines[1].starts_with("└─ ■ Shutdown finished in 4.2s │ handing over to systemd-shutdown"),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn the_timeline_keeps_only_the_slowest_finished_runs() {
    let quick_units: Vec<String> = (0..10)
        .map(|index| format!("run{index:02}.service"))
        .collect();
    let after: Vec<&str> = quick_units
        .iter()
        .map(String::as_str)
        .chain(["slow.service"])
        .collect();
    let mut state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("multi-user.target", &after),
            running("slow.service", &[], Duration::ZERO),
        ],
    );
    quick_units.iter().zip(10..).for_each(|(name, id)| {
        queue_unit(
            &mut state,
            id,
            running(name, &[], Duration::ZERO),
            Duration::ZERO,
        );
        state.finish_job(id, JobResult::Done, Duration::from_secs(u64::from(id - 9)));
    });
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(20), Size::new(110, 40));
    let screen = lines.join("\n");
    let timeline = lines
        .iter()
        .position(|line| line.contains(" Timeline "))
        .expect("timeline panel");
    let (tree, panel) = lines.split_at(timeline);
    assert!(tree.iter().all(|line| !line.contains('…')), "{screen}");
    let shown: Vec<&str> = quick_units
        .iter()
        .map(|name| name.trim_end_matches(".service"))
        .filter(|label| panel.iter().any(|line| line.contains(label)))
        .collect();
    assert_eq!(
        shown,
        ["run05", "run06", "run07", "run08", "run09"],
        "{screen}"
    );
}

fn explained_nvidia_failure() -> BootJobs {
    let mut state = boot_in_progress();
    state.explain_failure(
        "nvidia-powerd.service",
        FailureCause {
            reason: "exited with status 1".to_owned(),
            journal_excerpt: JournalExcerpt::Lines(vec![
                "ERROR! Failed to get system power limits".to_owned(),
                "giving up".to_owned(),
            ]),
        },
    );
    state
}

#[test]
fn a_failure_whose_journal_cannot_be_read_says_so() {
    let mut state = boot_in_progress();
    state.explain_failure(
        "nvidia-powerd.service",
        FailureCause {
            reason: "exited with status 1".to_owned(),
            journal_excerpt: JournalExcerpt::Unreadable,
        },
    );
    let lines =
        BootWatch::from(state).screen_text(Duration::from_millis(12_400), Size::new(110, 30));
    let screen = lines.join("\n");
    let failures = lines
        .iter()
        .position(|line| line.starts_with("─ Failures "))
        .expect("failure panel");
    assert!(
        lines[failures + 1].starts_with("× nvidia-powerd  exited with status 1"),
        "{screen}"
    );
    assert_eq!(
        lines[failures + 2].trim(),
        "the journal of this unit could not be read",
        "{screen}"
    );
}

#[test]
fn failures_show_their_reason_and_journal_lines_above_the_timeline() {
    let lines = BootWatch::from(explained_nvidia_failure())
        .screen_text(Duration::from_millis(12_400), Size::new(110, 30));
    let screen = lines.join("\n");
    let failures = lines
        .iter()
        .position(|line| line.contains(" Failures "))
        .expect("failure panel");
    let timeline = lines
        .iter()
        .position(|line| line.contains(" Timeline "))
        .expect("timeline panel");
    assert!(failures < timeline, "{screen}");
    assert_eq!(
        lines[failures + 1],
        "× nvidia-powerd  exited with status 1",
        "{screen}"
    );
    assert_eq!(
        lines[failures + 2],
        "   ERROR! Failed to get system power limits",
        "{screen}"
    );
    assert_eq!(lines[failures + 3], "   giving up", "{screen}");
}

#[test]
fn failure_lines_are_cut_to_a_narrow_screen() {
    let lines = BootWatch::from(explained_nvidia_failure())
        .screen_text(Duration::from_millis(12_400), Size::new(30, 30));
    let screen = lines.join("\n");
    let failures = lines
        .iter()
        .position(|line| line.contains(" Failures "))
        .expect("failure panel");
    assert_eq!(
        lines[failures + 1],
        "× nvidia-powerd  exited with …",
        "{screen}"
    );
    assert_eq!(
        lines[failures + 2],
        "   ERROR! Failed to get syste…",
        "{screen}"
    );
}

#[test]
fn dependency_failures_stay_out_of_the_failure_panel() {
    let mut state = queued_boot(
        Phase::Host,
        Duration::from_secs(1),
        [
            waiting("multi-user.target", &["web.service"]),
            waiting("web.service", &[]),
        ],
    );
    state.finish_job(2, JobResult::Dependency, Duration::from_secs(2));
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(3), SCREEN);
    let screen = lines.join("\n");
    assert!(!screen.contains(" Failures "), "{screen}");
    assert!(screen.contains("[×] web"), "{screen}");
    assert!(screen.contains("× 1 failed"), "{screen}");
}

#[test]
fn timed_out_and_dependency_failures_count_but_only_the_cause_is_listed() {
    let mut state = nested_boot_sample();
    state.finish_job(4, JobResult::Timeout, Duration::from_secs(2));
    state.finish_job(3, JobResult::Dependency, Duration::from_secs(2));
    let mut model = BootWatch::from(state);
    let lines = model.screen_text(Duration::from_secs(3), SCREEN);
    let screen = lines.join("\n");
    assert!(
        screen.contains("   │  └─ [×] nm-wait\n   │     └─ [×] nm"),
        "{screen}"
    );
    let failures = lines
        .iter()
        .position(|line| line.starts_with("─ Failures "))
        .expect("failure panel");
    assert_eq!(lines[failures + 1], "× nm", "{screen}");
    assert_eq!(
        model.footer_tally(Duration::from_secs(3), SCREEN),
        "√ 0 done  1 running  4 waiting  × 2 failed",
        "{screen}"
    );
}

#[test]
fn a_collected_job_on_a_multi_device_mount_source_is_not_a_failure() {
    let mut state = BootJobs::new(Phase::Initrd, &test_vocabulary());
    state.set_root("initrd.target".to_owned());
    queue_unit(
        &mut state,
        1,
        waiting("dev-nvme0n1p1:-dev-nvme1n1p3.device", &[]),
        Duration::from_millis(500),
    );
    state.finish_job(1, JobResult::Collected, Duration::from_secs(2));
    let mut model = BootWatch::from(state);
    let lines = model.screen_text(Duration::from_secs(3), SCREEN);
    assert_eq!(
        model.footer_tally(Duration::from_secs(3), SCREEN),
        "√ 1 done  0 running  0 waiting  × 0 failed",
        "{}",
        lines.join("\n")
    );
}

#[test]
fn a_unit_failing_while_its_job_is_queued_is_drawn_and_counted_once_as_failed() {
    let mut state = nested_boot_sample();
    state.update_activity(
        "nm.service",
        Activity {
            state: ActiveState::Failed,
            ..Activity::default()
        },
    );
    let mut model = BootWatch::from(state);
    let lines = model.screen_text(Duration::from_secs(3), SCREEN);
    let screen = lines.join("\n");
    assert!(screen.contains("   │     └─ [×] nm"), "{screen}");
    let failures = lines
        .iter()
        .position(|line| line.starts_with("─ Failures "))
        .expect("failure panel");
    assert_eq!(lines[failures + 1], "× nm", "{screen}");
    assert_eq!(
        model.footer_tally(Duration::from_secs(3), SCREEN),
        "√ 0 done  1 running  5 waiting  × 1 failed",
        "{screen}"
    );
    model
        .boot_screen
        .boot_jobs
        .finish_job(4, JobResult::Timeout, Duration::from_secs(2));
    let timed_out = model.screen_text(Duration::from_secs(3), SCREEN);
    let failures = timed_out
        .iter()
        .position(|line| line.starts_with("─ Failures "))
        .expect("failure panel");
    assert!(
        timed_out[failures + 2].starts_with("─ Timeline "),
        "{}",
        timed_out.join("\n")
    );
    assert!(
        model
            .footer_tally(Duration::from_secs(3), SCREEN)
            .ends_with("× 1 failed")
    );
}

#[test]
fn reconnecting_keeps_finished_units_and_the_boot_finishes_once_the_requeued_root_is_done() {
    let mut model = BootWatch::from(nested_boot_sample());
    model
        .boot_screen
        .boot_jobs
        .finish_job(7, JobResult::Done, Duration::from_secs(2));
    model.boot_screen.boot_jobs.forget_jobs();
    let reconnected = model.screen_text(Duration::from_secs(3), SCREEN);
    let screen = reconnected.join("\n");
    assert!(reconnected[1].starts_with("└─ Stage 2  3.0s"), "{screen}");
    assert!(
        reconnected
            .iter()
            .any(|line| line.starts_with("√ basic.target (1 unit)")),
        "{screen}"
    );
    assert!(
        model
            .footer_tally(Duration::from_secs(3), SCREEN)
            .starts_with("√ 1 done"),
        "{screen}"
    );
    model.boot_screen.boot_jobs.queue_job(
        20,
        "graphical.target",
        JobKind::BringsUp,
        Duration::from_secs(6),
    );
    model
        .boot_screen
        .boot_jobs
        .finish_job(20, JobResult::Done, Duration::from_secs(7));
    let finished = model.screen_text(Duration::from_millis(7500), SCREEN);
    assert!(
        finished[1].starts_with("└─ ■ Boot finished in 7.5s │ handing over to the console"),
        "{}",
        finished.join("\n")
    );
}

#[test]
fn a_display_manager_that_is_still_activating_does_not_finish_the_boot() {
    let mut state = nested_boot_sample();
    queue_unit(
        &mut state,
        20,
        waiting(HANDOFF_UNIT, &[]),
        Duration::from_millis(500),
    );
    state.update_activity(HANDOFF_UNIT, activating(Duration::from_secs(6)));
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(7), SCREEN);
    let screen = lines.join("\n");
    assert!(lines[1].starts_with("└─ Stage 2  7.0s"), "{screen}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("   └─ [-] display-manager")),
        "{screen}"
    );
}

#[test]
fn the_initrd_keeps_running_when_systemd_reports_the_boot_finished() {
    let mut state = BootJobs::new(Phase::Initrd, &test_vocabulary());
    state.set_root("initrd.target".to_owned());
    state.update(BootChange::BootFinished);
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(3), SCREEN);
    assert!(
        lines[1].starts_with("└─ Initrd   3.0s"),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn stopping_units_run_on_the_timeline_from_when_they_began_stopping() {
    let mut model = BootWatch::from(BootJobs::new(Phase::Shutdown, &test_vocabulary()));
    model
        .boot_screen
        .boot_jobs
        .set_root("poweroff.target".to_owned());
    model.boot_screen.boot_jobs.origin = Duration::from_secs(1);
    model
        .boot_screen
        .boot_jobs
        .track_unit(facts("db.service", &[]), Activity::default());
    model.boot_screen.boot_jobs.queue_job(
        1,
        "db.service",
        JobKind::TakesDown,
        Duration::from_secs(1),
    );
    model.boot_screen.boot_jobs.update_activity(
        "db.service",
        Activity {
            state: ActiveState::Deactivating,
            active_exit: TransitionTime::At(Duration::from_millis(1200)),
            ..Activity::default()
        },
    );
    let stopping = model.screen_text(Duration::from_millis(2500), SCREEN);
    let screen = stopping.join("\n");
    assert!(stopping[2].starts_with("   └─ [/] db"), "{screen}");
    assert!(stopping[2].ends_with("1.30s"), "{screen}");
    model
        .boot_screen
        .boot_jobs
        .finish_job(1, JobResult::Done, Duration::from_millis(2700));
    let stopped = model.screen_text(Duration::from_secs(3), SCREEN);
    assert!(
        stopped.iter().any(|line| line.starts_with("√ db ")),
        "{}",
        stopped.join("\n")
    );
}

#[test]
fn the_timeout_column_counts_from_the_start_to_the_earliest_timer() {
    let state = queued_boot(
        Phase::Host,
        Duration::from_secs(1),
        [
            running("web.service", &[], Duration::from_secs(3)).timing_out(UnitTimeouts {
                start: TimeLimit::Within(Duration::from_secs(90)),
                job: TimeLimit::Within(Duration::from_secs(10)),
                ..UnitTimeouts::default()
            }),
        ],
    );
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(9), SCREEN);
    let screen = lines.join("\n");
    assert!(lines[1].ends_with("Timeout"), "{screen}");
    assert!(lines[2].ends_with("6.00s        8s"), "{screen}");
}

#[test]
fn stopping_units_show_their_stop_timeout() {
    let mut state = queued_boot(
        Phase::Shutdown,
        Duration::ZERO,
        [waiting("db.service", &[])
            .stopping()
            .timing_out(UnitTimeouts {
                start: TimeLimit::Within(Duration::from_secs(5)),
                stop: TimeLimit::Within(Duration::from_secs(90)),
                ..UnitTimeouts::default()
            })],
    );
    state.update_activity(
        "db.service",
        Activity {
            state: ActiveState::Deactivating,
            active_exit: TransitionTime::At(Duration::from_secs(2)),
            ..Activity::default()
        },
    );
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(9), SCREEN);
    assert!(
        lines[2].ends_with("7.00s     1m30s"),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn the_spinner_of_a_running_unit_turns_every_tenth_of_a_second() {
    let marker_at = |now: Duration| {
        let lines = BootWatch::from(boot_in_progress()).screen_text(now, SCREEN);
        let docker_row = lines
            .iter()
            .find(|line| line.contains("] docker"))
            .expect("docker row")
            .clone();
        let marker_start = docker_row.find('[').expect("marker");
        docker_row[marker_start..marker_start + 3].to_owned()
    };
    let turned: Vec<String> = (0..5)
        .map(|step| {
            marker_at(
                Duration::from_millis(12_400)
                    + Duration::from_millis(100) * step
                    + Duration::from_millis(16),
            )
        })
        .collect();
    assert_eq!(turned, ["[|]", "[/]", "[-]", "[\\]", "[|]"]);
}

#[test]
fn descriptions_that_repeat_the_name_are_left_out() {
    let state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            running(
                "multi-user.target",
                &["greetd.service"],
                Duration::from_secs(1),
            )
            .described("Multi-User System"),
            running("greetd.service", &[], Duration::from_secs(1)).described("Greetd"),
        ],
    );
    let screen = BootWatch::from(state)
        .screen_text(Duration::from_secs(2), SCREEN)
        .join("\n");
    assert!(screen.contains("Multi-User System"), "{screen}");
    assert!(!screen.contains("Greetd"), "{screen}");
}

const COLORED_AT: Duration = Duration::from_millis(12_400);

#[test]
fn the_theme_palette_colors_a_truecolor_terminal_but_not_the_console() {
    let mut themed = BootWatch::from(boot_in_progress());
    themed.color_settings = ColorSettings {
        palette: SemanticPalette {
            running: Base16Slot::Base0A,
            ..SemanticPalette::default()
        },
        ..ColorSettings::default()
    };
    themed.console_claim.console_look.console_palette = ConsolePalette::TrueColorTerminal;
    assert_eq!(
        themed.tree_marker_color(COLORED_AT, "docker"),
        Base16Scheme::default().color_in_slot(Base16Slot::Base0A)
    );
    let mut plain = BootWatch::from(boot_in_progress());
    themed.console_claim.console_look.console_palette = ConsolePalette::SixteenColorVt;
    plain.console_claim.console_look.console_palette = ConsolePalette::SixteenColorVt;
    assert_eq!(
        themed.tree_marker_color(COLORED_AT, "docker"),
        plain.tree_marker_color(COLORED_AT, "docker")
    );
}

#[test]
fn the_console_palette_colors_the_console_but_not_a_truecolor_terminal() {
    let mut themed = BootWatch::from(boot_in_progress());
    themed.color_settings = ColorSettings {
        console_palette: SemanticPalette {
            waiting: Color::LightBlue,
            ..SemanticPalette::default()
        },
        ..ColorSettings::default()
    };
    themed.console_claim.console_look.console_palette = ConsolePalette::SixteenColorVt;
    assert_eq!(
        themed.tree_marker_color(COLORED_AT, "web"),
        Color::LightBlue
    );
    let mut plain = BootWatch::from(boot_in_progress());
    themed.console_claim.console_look.console_palette = ConsolePalette::TrueColorTerminal;
    plain.console_claim.console_look.console_palette = ConsolePalette::TrueColorTerminal;
    assert_eq!(
        themed.tree_marker_color(COLORED_AT, "web"),
        plain.tree_marker_color(COLORED_AT, "web")
    );
}

#[test]
fn the_header_has_no_segment_backgrounds_without_truecolor() {
    let mut model = BootWatch::from(boot_in_progress());
    model.console_claim.console_look.console_palette = ConsolePalette::SixteenColorVt;
    assert_eq!(model.drawn(COLORED_AT, SCREEN)[(1, 0)].bg, Color::Reset);
}
