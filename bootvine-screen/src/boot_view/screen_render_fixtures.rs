use std::time::Duration;

use ratatui_core::{backend::TestBackend, buffer::Buffer, terminal::Terminal};

use super::{BootView, PasswordPrompt, project_boot};
use crate::{
    boot_model::{BootState, JobResult, Phase, boot_origin::BootOrigin},
    boot_test_fixtures::{MS, queued_boot, running, waiting},
    screen_settings::{color_scheme::Colors, config_file::Timing, font_glyphs::Glyphs},
};

pub(super) fn render(state: &BootState, now: Duration, width: u16, height: u16) -> Vec<String> {
    screen_lines(&render_prompted(state, now, width, height, None))
}

pub(super) fn render_in_font(
    state: &BootState,
    now: Duration,
    width: u16,
    height: u16,
    glyphs: &Glyphs,
) -> Vec<String> {
    screen_lines(&draw_screen(state, now, width, height, None, glyphs))
}

pub(super) fn render_prompted(
    state: &BootState,
    now: Duration,
    width: u16,
    height: u16,
    password_prompt: Option<PasswordPrompt>,
) -> Buffer {
    draw_screen(
        state,
        now,
        width,
        height,
        password_prompt,
        &Glyphs::default(),
    )
}

fn draw_screen(
    state: &BootState,
    now: Duration,
    width: u16,
    height: u16,
    password_prompt: Option<PasswordPrompt>,
    glyphs: &Glyphs,
) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test backend");
    let timing = Timing::default();
    let projection = project_boot(state, &timing, now);
    terminal
        .draw(|frame| {
            frame.render_widget(
                BootView {
                    state,
                    projection: &projection,
                    colors: &Colors::default(),
                    timing: &timing,
                    glyphs,
                    now,
                    origin: &ryzen_origin(),
                    password_prompt,
                },
                frame.area(),
            );
        })
        .expect("draw");
    terminal.backend().buffer().clone()
}

pub(super) fn ryzen_origin() -> BootOrigin {
    BootOrigin {
        host: "ryzen".to_owned(),
        system: Some("NixOS 26.11".to_owned()),
        generation: Some("2771".to_owned()),
        kernel: "Linux 7.2.9".to_owned(),
    }
}

pub(super) fn screen_lines(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (0..area.height)
        .map(|y| {
            let line: String = (0..area.width)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect();
            line.trim_end().to_owned()
        })
        .collect()
}

pub(super) fn boot_in_progress() -> BootState {
    let mut state = queued_boot(
        Phase::Host,
        1000 * MS,
        [
            waiting("graphical.target", &["multi-user.target"]),
            waiting(
                "multi-user.target",
                &["docker.service", "systemd-rfkill.service", "web.service"],
            ),
            running("docker.service", &[], 9000 * MS),
            running("systemd-rfkill.service", &[], 6000 * MS),
            waiting("web.service", &[]),
            waiting("sysinit.target", &[]),
            waiting("nvidia-powerd.service", &[]),
            running("udev-settle.service", &[], 2000 * MS),
        ],
    );
    state.finish_job(6, JobResult::Done, 4000 * MS);
    state.finish_job(7, JobResult::Failed, 5000 * MS);
    state.finish_job(8, JobResult::Done, 3500 * MS);
    state
}

pub(super) fn chain_boot() -> BootState {
    queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("graphical.target", &["network-wait.service"]),
            waiting("network-wait.service", &["network.target"]),
            waiting("network.target", &["network-manager.service"]),
            waiting("network-manager.service", &["dbus.service"]),
            waiting("dbus.service", &["udev-settle.service"]),
            running("udev-settle.service", &[], 1000 * MS),
        ],
    )
}

pub(super) fn described_boot() -> BootState {
    queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            running(
                "multi-user.target",
                &["docker.service", "systemd-rfkill.service"],
                1000 * MS,
            )
            .described("Multi-User System"),
            running("docker.service", &[], 1000 * MS)
                .described("Docker Application Container Engine"),
            running("systemd-rfkill.service", &[], 1000 * MS)
                .described("Load/Save RF Kill Switch Status"),
        ],
    )
}
