use std::{ops::RangeInclusive, time::Duration};

use ratatui_core::{backend::TestBackend, buffer::Buffer, layout::Size, terminal::Terminal};

use super::{BootView, ShownPrompt, project_boot};
use crate::{
    boot_model::{
        BootState, JobResult, Phase,
        boot_origin::{BootOrigin, OriginDetail},
    },
    boot_test_fixtures::{MS, queued_boot, running, waiting},
    boot_view::console_palette::ConsolePalette,
    screen_settings::{
        color_scheme::{ColorSettings, ResolvedColors},
        config_file::Timing,
        font_glyphs::Glyphs,
    },
};

pub(super) fn render(state: &BootState, now: Duration, width: u16, height: u16) -> Vec<String> {
    screen_lines(&render_prompted(
        state,
        now,
        width,
        height,
        ShownPrompt::Hidden,
    ))
}

pub(super) fn draw_in_font(
    state: &BootState,
    now: Duration,
    size: Size,
    glyphs: &Glyphs,
    colors: ResolvedColors,
) -> Buffer {
    draw_screen(state, now, size, ShownPrompt::Hidden, glyphs, colors)
}

const RICH_ONLY_GLYPHS: &str = "┣┗┃━╸╭╰⏸∑⏱";

const BASIC_PRIVATE_USE: RangeInclusive<char> = '\u{e000}'..='\u{f8ff}';
const FIRST_SUPPLEMENTARY_PRIVATE_USE: char = '\u{f0000}';

pub(super) fn classic_unicode_glyphs() -> Glyphs {
    Glyphs::fitting(|symbol| {
        !RICH_ONLY_GLYPHS.contains(symbol)
            && !BASIC_PRIVATE_USE.contains(&symbol)
            && symbol < FIRST_SUPPLEMENTARY_PRIVATE_USE
    })
}

pub(super) fn render_prompted(
    state: &BootState,
    now: Duration,
    width: u16,
    height: u16,
    password_prompt: ShownPrompt,
) -> Buffer {
    draw_screen(
        state,
        now,
        Size::new(width, height),
        password_prompt,
        &classic_unicode_glyphs(),
        ColorSettings::default().resolved(ConsolePalette::Terminal),
    )
}

fn draw_screen(
    state: &BootState,
    now: Duration,
    size: Size,
    password_prompt: ShownPrompt,
    glyphs: &Glyphs,
    colors: ResolvedColors,
) -> Buffer {
    let mut terminal =
        Terminal::new(TestBackend::new(size.width, size.height)).expect("test backend");
    let timing = Timing::default();
    let projection = project_boot(state, &timing, now);
    terminal
        .draw(|frame| {
            frame.render_widget(
                BootView {
                    state,
                    projection: &projection,
                    colors,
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
        system: OriginDetail::Known("NixOS 26.11".to_owned()),
        generation: OriginDetail::Known("2771".to_owned()),
        kernel: "Linux 7.2.9".to_owned(),
    }
}

pub(super) fn screen_lines(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (0..area.height)
        .map(|row| {
            let line: String = (0..area.width)
                .map(|column| buffer[(column, row)].symbol().to_owned())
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
