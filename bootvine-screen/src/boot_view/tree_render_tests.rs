use std::time::Duration;

use ratatui_core::layout::Size;
use unicode_width::UnicodeWidthStr;

use super::screen_render_fixtures::{
    LINE_FEED, SCREEN, boot_in_progress, chain_boot, described_boot,
};
use crate::{
    boot_model::{
        ActiveState, Activity, BootJobs, JobResult, Phase, TimeLimit, TransitionTime, UnitTimeouts,
    },
    boot_test_fixtures::{nested_boot_sample, queue_unit, queued_boot, running, waiting},
    screen_components::screen_application::BootWatch,
};

#[test]
fn failures_stay_in_the_stage_that_wanted_them() {
    let mut state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("multi-user.target", &["basic.target", "web.service"]),
            waiting("basic.target", &["flaky.service", "quick.service"]),
            waiting("flaky.service", &[]),
            waiting("quick.service", &[]),
            waiting("web.service", &[]),
        ],
    );
    state.finish_job(3, JobResult::Failed, Duration::from_secs(1));
    state.finish_job(4, JobResult::Done, Duration::from_secs(1));
    state.finish_job(2, JobResult::Done, Duration::from_millis(1500));
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(5), SCREEN);
    let screen = lines.join(LINE_FEED);
    assert!(lines[2].starts_with("   ├─ √ basic.target"), "{screen}");
    assert!(lines[3].starts_with("   │  ╰─ [×] flaky"), "{screen}");
    assert!(
        lines[4].starts_with("   ╰─ ● multi-user.target"),
        "{screen}"
    );
    assert!(lines[5].starts_with("      ╰─ [ ] web"), "{screen}");
    assert!(!screen.contains("quick"), "{screen}");
}

#[test]
fn finished_units_linger_in_place_before_leaving() {
    let mut model = BootWatch::from(queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("multi-user.target", &["early.service", "late.service"]),
            running("early.service", &[], Duration::ZERO),
            running("late.service", &[], Duration::ZERO),
        ],
    ));
    model
        .boot_screen
        .boot_jobs
        .finish_job(2, JobResult::Done, Duration::from_secs(3));
    let lingering = model.screen_text(Duration::from_secs(4), SCREEN);
    let screen = lingering.join(LINE_FEED);
    assert!(lingering[3].starts_with("      ├─ [√] early"), "{screen}");
    assert!(lingering[4].starts_with("      ╰─ [|] late"), "{screen}");
    let gone = model.screen_text(Duration::from_millis(5500), SCREEN);
    let tree: Vec<&String> = gone
        .iter()
        .take_while(|line| !line.contains(" Timeline "))
        .collect();
    assert!(
        tree.iter().all(|line| !line.contains("early")),
        "{}",
        gone.join(LINE_FEED)
    );
}

#[test]
fn only_running_units_carry_a_timer() {
    let lines =
        BootWatch::from(boot_in_progress()).screen_text(Duration::from_millis(12_400), SCREEN);
    let screen = lines.join(LINE_FEED);
    assert!(lines[2].ends_with("multi-user.target"), "{screen}");
    assert!(lines[3].ends_with("6.40s"), "{screen}");
    assert!(lines[5].ends_with("web"), "{screen}");
}

fn timing_out_boot() -> BootJobs {
    let start_timeout = UnitTimeouts {
        start: TimeLimit::Within(Duration::from_secs(90)),
        ..UnitTimeouts::default()
    };
    queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting(
                "multi-user.target",
                &["slow.service", "quick.service", "unlimited.service"],
            ),
            running("slow.service", &[], Duration::from_secs(1)).timing_out(start_timeout),
            running("quick.service", &[], Duration::from_secs(5)).timing_out(start_timeout),
            running("unlimited.service", &[], Duration::from_secs(1)),
        ],
    )
}

#[test]
fn slow_runs_show_their_timeout_in_a_column() {
    let lines = BootWatch::from(timing_out_boot()).screen_text(Duration::from_millis(7400), SCREEN);
    let screen = lines.join(LINE_FEED);
    assert!(
        lines
            .iter()
            .find(|line| line.contains("Running"))
            .expect("Running")
            .ends_with("Timeout"),
        "{screen}"
    );
    assert!(
        lines
            .iter()
            .find(|line| line.contains("slow"))
            .expect("slow")
            .ends_with("6.40s     1m30s"),
        "{screen}"
    );
    assert!(
        lines
            .iter()
            .find(|line| line.contains("quick"))
            .expect("quick")
            .ends_with("2.40s"),
        "{screen}"
    );
    assert!(
        lines
            .iter()
            .find(|line| line.contains("unlimited"))
            .expect("unlimited")
            .ends_with("6.40s"),
        "{screen}"
    );
}

#[test]
fn the_timeout_column_waits_for_a_slow_run() {
    let lines = BootWatch::from(timing_out_boot()).screen_text(Duration::from_secs(4), SCREEN);
    assert!(
        lines.iter().all(|line| !line.contains("Timeout")),
        "{}",
        lines.join(LINE_FEED)
    );
}

#[test]
fn narrow_screens_keep_the_timeout() {
    let lines = BootWatch::from(timing_out_boot())
        .screen_text(Duration::from_millis(7400), Size::new(50, 24));
    assert!(
        lines
            .iter()
            .find(|line| line.contains("slow"))
            .expect("slow")
            .ends_with("1m30s"),
        "{}",
        lines.join(LINE_FEED)
    );
}

#[test]
fn chains_stay_unfolded_while_they_fit() {
    let lines = BootWatch::from(chain_boot()).screen_text(Duration::from_secs(5), SCREEN);
    let screen = lines.join(LINE_FEED);
    assert!(
        lines[3].starts_with("      ╰─ [ ] network-wait"),
        "{screen}"
    );
    assert!(
        lines[4].starts_with("         ╰─ network.target"),
        "{screen}"
    );
    assert!(
        lines[7].starts_with("                  ╰─ [-] udev-settle"),
        "{screen}"
    );
}

#[test]
fn chains_fold_when_short_and_shorten_to_their_ends_when_narrow() {
    let short =
        BootWatch::from(chain_boot()).screen_text(Duration::from_secs(5), Size::new(110, 9));
    assert!(
        short[3].starts_with("      ╰─ [ ] network-wait ─ network.target ─ network-manager ─ dbus"),
        "{}",
        short.join(LINE_FEED)
    );
    assert!(
        short[4].starts_with("         ╰─ [-] udev-settle"),
        "{}",
        short.join(LINE_FEED)
    );
    let narrow =
        BootWatch::from(chain_boot()).screen_text(Duration::from_secs(5), Size::new(46, 8));
    assert!(
        narrow[3].starts_with("      ╰─ [ ] network-wait ─ … ─ dbus"),
        "{}",
        narrow.join(LINE_FEED)
    );
}

#[test]
fn descriptions_line_up_in_a_column() {
    let lines = BootWatch::from(described_boot()).screen_text(Duration::from_secs(3), SCREEN);
    let screen = lines.join(LINE_FEED);
    let column_of = |text: &str| {
        lines
            .iter()
            .find_map(|line| line.find(text).map(|at| line[..at].width()))
            .unwrap_or_else(|| panic!("{text} missing{LINE_FEED}{screen}"))
    };
    assert_eq!(column_of("Multi-User System"), column_of("Description"));
    assert_eq!(
        column_of("Multi-User System"),
        column_of("Docker Application")
    );
    assert_eq!(
        column_of("Multi-User System"),
        column_of("Load/Save RF Kill")
    );
    assert!(column_of("Multi-User System") > column_of("systemd-rfkill"));
}

#[test]
fn non_service_units_carry_their_kind() {
    let mut state = described_boot();
    queue_unit(
        &mut state,
        9,
        running("docker.socket", &[], Duration::from_secs(1))
            .described("Docker Socket for the API"),
        Duration::ZERO,
    );
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(3), SCREEN);
    let screen = lines.join(LINE_FEED);
    let socket_row = lines
        .iter()
        .find(|line| line.contains("Docker Socket"))
        .unwrap_or_else(|| panic!("{screen}"));
    assert!(socket_row.contains("[-] docker "), "{screen}");
    assert!(socket_row.contains(" Socket "), "{screen}");
    assert!(
        BootWatch::from(described_boot())
            .screen_text(Duration::from_secs(3), SCREEN)
            .iter()
            .all(|line| !line.contains(" Socket ")),
        "{screen}"
    );
}

#[test]
fn narrow_screens_keep_names_and_drop_descriptions() {
    let lines =
        BootWatch::from(described_boot()).screen_text(Duration::from_secs(3), Size::new(40, 24));
    let screen = lines.join(LINE_FEED);
    assert!(screen.contains("systemd-rfkill"), "{screen}");
    assert!(!screen.contains("Docker"), "{screen}");
}

#[test]
fn overflowing_trees_are_cut_with_a_count() {
    let names: Vec<String> = (0..30).map(|id| format!("unit{id:02}.service")).collect();
    let state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        names.iter().map(|name| waiting(name, &[])),
    );
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(1), Size::new(110, 20));
    assert!(
        lines.iter().any(|line| line.starts_with("   … ")),
        "{}",
        lines.join(LINE_FEED)
    );
}

#[test]
fn waiting_units_nest_under_what_waits_on_them() {
    assert_eq!(
        BootWatch::from(nested_boot_sample()).tree_rows(Duration::from_secs(5), SCREEN),
        [
            "   ├─ ● basic.target",
            "   ├─ ○ multi-user.target",
            "   │  ├─ [-] docker",
            "   │  │  ╰─ [ ] containerd",
            "   │  ╰─ [ ] nm-wait",
            "   │     ╰─ [-] nm",
            "   ╰─ ○ graphical.target",
        ]
    );
}

#[test]
fn a_unit_sits_in_the_earliest_stage_that_waits_on_it() {
    let state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting(
                "multi-user.target",
                &["basic.target", "dbus.service", "web.service"],
            ),
            waiting("basic.target", &["dbus.service"]),
            running("dbus.service", &[], Duration::ZERO),
            waiting("web.service", &[]),
        ],
    );
    assert_eq!(
        BootWatch::from(state).tree_rows(Duration::from_secs(5), SCREEN),
        [
            "   ├─ ● basic.target",
            "   │  ╰─ [-] dbus",
            "   ╰─ ○ multi-user.target",
            "      ╰─ [ ] web",
        ]
    );
}

#[test]
fn units_nest_under_the_deepest_waiting_unit() {
    let state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting(
                "demo.target",
                &["report.service", "web.service", "db.service"],
            ),
            waiting("report.service", &["web.service"]),
            waiting("web.service", &["db.service"]),
            running("db.service", &[], Duration::ZERO),
        ],
    );
    assert_eq!(
        BootWatch::from(state).tree_rows(Duration::from_secs(5), SCREEN),
        [
            "   ╰─ ● demo.target",
            "      ╰─ [ ] report",
            "         ╰─ [ ] web",
            "            ╰─ [-] db",
        ]
    );
}

#[test]
fn stopping_units_wait_on_what_was_ordered_after_them() {
    let state = queued_boot(
        Phase::Shutdown,
        Duration::ZERO,
        [
            waiting("poweroff.target", &["shutdown.target"]),
            waiting("shutdown.target", &[]).ordered_before(&["poweroff.target"]),
            waiting("network.target", &[])
                .ordered_before(&["web.service"])
                .stopping(),
            running("web.service", &["network.target"], Duration::ZERO).stopping(),
        ],
    );
    assert_eq!(
        BootWatch::from(state).tree_rows(Duration::from_secs(5), SCREEN),
        [
            "   ├─ ● shutdown.target",
            "   ├─ ○ poweroff.target",
            "   ╰─ network.target",
            "      ╰─ [-] web",
        ]
    );
}

#[test]
fn starting_units_wait_on_stops_ordered_either_way() {
    let state = queued_boot(
        Phase::Shutdown,
        Duration::ZERO,
        [
            waiting("shutdown.target", &[]).ordered_before(&["db.service"]),
            running("db.service", &["shutdown.target"], Duration::ZERO).stopping(),
        ],
    );
    assert_eq!(
        BootWatch::from(state).tree_rows(Duration::from_secs(5), SCREEN),
        ["   ╰─ ● shutdown.target", "      ╰─ [-] db"]
    );
}

#[test]
fn ordering_cycles_show_each_unit_once() {
    let state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("a.service", &["b.service"]),
            running("b.service", &["a.service"], Duration::ZERO),
        ],
    );
    assert_eq!(
        BootWatch::from(state).tree_rows(Duration::from_secs(5), SCREEN),
        ["   ╰─ [ ] a", "      ╰─ [-] b"]
    );
}

#[test]
fn devices_show_their_description() {
    let state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("local-fs.target", &["dev-nvme1n1.device"]),
            running("dev-nvme1n1.device", &[], Duration::ZERO).described("Lexar SSD NM790 2TB"),
        ],
    );
    assert_eq!(
        BootWatch::from(state).tree_rows(Duration::from_secs(5), SCREEN),
        [
            "   ╰─ ● local-fs.target",
            "      ╰─ [-] Lexar SSD NM790 2TB"
        ]
    );
}

#[test]
fn short_screens_keep_running_units_and_bring_back_waiting_ones_as_rows_allow() {
    let state = queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("root.target", &["a.service", "b.service"]),
            waiting("a.service", &["a1.service"]),
            waiting("a1.service", &["a2.service"]),
            waiting("a2.service", &[]),
            running("b.service", &[], Duration::ZERO),
        ],
    );
    let mut model = BootWatch::from(state);
    let short_screen = Size::new(110, 7);
    assert_eq!(
        model.tree_rows(Duration::from_secs(5), short_screen),
        ["   ╰─ ● root.target", "      ╰─ [-] b"]
    );
    assert_eq!(
        model.screen_text(Duration::from_secs(5), short_screen)[4],
        "   … 3 more"
    );
    assert_eq!(
        model.tree_rows(Duration::from_secs(5), Size::new(110, 8)),
        ["   ╰─ ● root.target", "      ├─ [-] b", "      ╰─ [ ] a",]
    );
    assert_eq!(
        model.tree_rows(Duration::from_secs(5), Size::new(110, 9)),
        [
            "   ╰─ ● root.target",
            "      ├─ [-] b",
            "      ╰─ [ ] a",
            "         ╰─ [ ] a1",
            "            ╰─ [ ] a2",
        ]
    );
}

#[test]
fn finished_units_leave_the_tree_and_count_toward_their_milestone() {
    let mut state = nested_boot_sample();
    state.finish_job(6, JobResult::Done, Duration::from_millis(3500));
    state.finish_job(7, JobResult::Done, Duration::from_secs(4));
    state.update_activity(
        "basic.target",
        Activity {
            state: ActiveState::Active,
            inactive_exit: TransitionTime::Unreported,
            active_enter: TransitionTime::At(Duration::from_secs(4)),
            active_exit: TransitionTime::Unreported,
        },
    );
    let mut model = BootWatch::from(state);
    let lines = model.screen_text(Duration::from_secs(9), SCREEN);
    let screen = lines.join(LINE_FEED);
    assert!(
        model
            .tree_rows(Duration::from_secs(9), SCREEN)
            .iter()
            .all(|row| !row.contains("basic.target") && !row.contains("containerd")),
        "{screen}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("√ basic.target (2 units)")),
        "{screen}"
    );
}

#[test]
fn shutdown_counts_toward_its_own_milestones_and_keeps_running() {
    let mut state = queued_boot(
        Phase::Shutdown,
        Duration::ZERO,
        [
            waiting("poweroff.target", &[]),
            waiting("shutdown.target", &[]),
            waiting("db.service", &[]).stopping(),
        ],
    );
    state.finish_job(3, JobResult::Done, Duration::from_millis(500));
    state.finish_job(2, JobResult::Done, Duration::from_millis(600));
    state.finish_job(1, JobResult::Done, Duration::from_millis(700));
    let lines = BootWatch::from(state).screen_text(Duration::from_secs(9), SCREEN);
    let screen = lines.join(LINE_FEED);
    assert!(lines[1].ends_with("Running"), "{screen}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("√ shutdown.target (2 units)")),
        "{screen}"
    );
}
