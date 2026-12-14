use std::{path::PathBuf, rc::Rc, time::Duration};

use ratatui_core::{
    buffer::Buffer,
    layout::{Position, Rect, Size},
    style::Color,
};
use unicode_names2_macros::named_char;

use crate::{
    boot_model::{
        BootJobs, FailureCause, JobResult, JournalExcerpt, Phase, Scope,
        boot_origin::{BootOrigin, BootedGeneration, GenerationVariant, SystemName},
    },
    boot_test_fixtures::{queued_boot, running, waiting},
    boot_view::console_palette::{ConsoleLook, ConsolePalette},
    screen_components::{
        boot_screen::BootScreen,
        component::{Component, Viewed},
        console_claim::{ConsoleClaim, Foreground, MarkerPresence, OwnConsole},
        handover::Handover,
        password_request::{
            PasswordRequest, PromptAsker, PromptDeadline, RequestHint, TypingDisplay,
        },
        prompt::Prompt,
        screen_application::{BootWatch, Message, ScreenView},
    },
    screen_glyphs::Glyphs,
    screen_settings::{color_scheme::Colors, config_file::Timing},
};

pub(super) const LINE_FEED: &str = concat!(named_char!("LINE FEED"));
pub(super) const SCREEN: Size = Size::new(110, 24);
const BOOTVINE_TERMINAL: u16 = 12;
const TREE_DRAWING: [char; 4] = ['│', '├', '└', '─'];

impl From<BootJobs> for BootWatch {
    fn from(boot: BootJobs) -> Self {
        Self {
            boot_screen: BootScreen::new(boot, Timing::default(), Duration::ZERO),
            boot_origin: ryzen_origin(),
            screen_colors: Colors::default(),
            watch_scope: Scope::System,
            password_prompt: Prompt::default(),
            console_claim: ConsoleClaim::new(
                OwnConsole::Virtual(BOOTVINE_TERMINAL),
                Foreground::Holding,
                MarkerPresence::Absent,
                ConsoleLook {
                    glyph_table: Rc::new(Glyphs::default()),
                    console_palette: ConsolePalette::Terminal,
                },
            ),
            handover_state: Handover::Watching,
        }
    }
}

impl BootWatch {
    pub(super) fn received(&mut self, messages: impl IntoIterator<Item = Message>, now: Duration) {
        messages.into_iter().for_each(|message| {
            let _ = self.update(message, now);
        });
    }

    pub(super) fn drawn(&mut self, now: Duration, size: Size) -> Buffer {
        self.boot_screen.project(now);
        let ScreenView::Boot(boot_view) = self.view(now) else {
            panic!("the model shows no boot screen");
        };
        let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, size)));
        boot_view.paint(self.console_claim.console_look.console_palette, &mut buffer);
        let glyph_table = &self.console_claim.console_look.glyph_table;
        let outside_glyph_table: String = buffer
            .content
            .iter()
            .flat_map(|cell| cell.symbol().chars())
            .filter(|symbol| {
                !symbol.is_ascii() && !glyph_table.drawn_symbols().any(|drawn| drawn == *symbol)
            })
            .collect();
        assert!(
            outside_glyph_table.is_empty(),
            "{outside_glyph_table:?} drawn outside the {:?} glyph table",
            glyph_table.tier
        );
        buffer
    }

    pub(super) fn screen_text(&mut self, now: Duration, size: Size) -> Vec<String> {
        let buffer = self.drawn(now, size);
        (0..buffer.area.height)
            .map(|row| {
                let line: String = (0..buffer.area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect();
                line.trim_end().to_owned()
            })
            .collect()
    }

    pub(super) fn tree_rows(&mut self, now: Duration, size: Size) -> Vec<String> {
        self.screen_text(now, size)
            .into_iter()
            .skip(2)
            .take_while(|line| {
                !line.is_empty() && !line.starts_with('─') && !line.starts_with("   … ")
            })
            .map(|line| {
                let label_start = line
                    .find(|symbol: char| !symbol.is_whitespace() && !TREE_DRAWING.contains(&symbol))
                    .unwrap_or(line.len());
                let label_end = line[label_start..]
                    .find("     ")
                    .map_or(line.len(), |offset| label_start + offset);
                line[..label_end].to_owned()
            })
            .collect()
    }

    pub(super) fn on_console_with_font(mut self, covered: impl Fn(char) -> bool) -> Self {
        self.console_claim.console_look = ConsoleLook {
            glyph_table: Rc::new(Glyphs::fitting(covered)),
            console_palette: ConsolePalette::SixteenColorVt,
        };
        self
    }

    pub(super) fn tree_marker_color(&mut self, now: Duration, label: &str) -> Color {
        let lines = self.screen_text(now, SCREEN);
        let (row, line) = lines
            .iter()
            .enumerate()
            .find(|(_, line)| line.contains(&format!("] {label}")))
            .expect("a tree row with the label");
        let label_start = line.find(label).expect("the label on its row");
        let label_column = line[..label_start].chars().count();
        let marker = Position::new(
            u16::try_from(label_column - 3).expect("a column fits in u16"),
            u16::try_from(row).expect("a row fits in u16"),
        );
        self.drawn(now, SCREEN)[marker].fg
    }

    pub(super) fn footer_tally(&mut self, now: Duration, size: Size) -> String {
        self.screen_text(now, size)
            .into_iter()
            .rev()
            .find(|line| line.starts_with("√ ") || line.starts_with("+ ") || line.starts_with("∑ "))
            .expect("a footer tally")
    }
}

pub(super) fn ryzen_origin() -> BootOrigin {
    BootOrigin {
        host: "ryzen".to_owned(),
        system: SystemName::NixOs {
            version: "26.11".to_owned(),
        },
        generation: BootedGeneration::Known {
            number: 2771,
            variant: GenerationVariant::Base,
        },
        kernel: "Linux 7.2.9".to_owned(),
    }
}

pub(super) fn boot_in_progress() -> BootJobs {
    let mut state = queued_boot(
        Phase::Host,
        Duration::from_secs(1),
        [
            waiting("graphical.target", &["multi-user.target"]),
            waiting(
                "multi-user.target",
                &["docker.service", "systemd-rfkill.service", "web.service"],
            ),
            running("docker.service", &[], Duration::from_secs(9)),
            running("systemd-rfkill.service", &[], Duration::from_secs(6)),
            waiting("web.service", &[]),
            waiting("sysinit.target", &[]),
            waiting("nvidia-powerd.service", &[]),
            running("udev-settle.service", &[], Duration::from_secs(2)),
        ],
    );
    state.finish_job(6, JobResult::Done, Duration::from_secs(4));
    state.finish_job(7, JobResult::Failed, Duration::from_secs(5));
    state.finish_job(8, JobResult::Done, Duration::from_millis(3500));
    state
}

pub(super) fn chain_boot() -> BootJobs {
    queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            waiting("graphical.target", &["network-wait.service"]),
            waiting("network-wait.service", &["network.target"]),
            waiting("network.target", &["network-manager.service"]),
            waiting("network-manager.service", &["dbus.service"]),
            waiting("dbus.service", &["udev-settle.service"]),
            running("udev-settle.service", &[], Duration::from_secs(1)),
        ],
    )
}

pub(super) fn described_boot() -> BootJobs {
    queued_boot(
        Phase::Host,
        Duration::ZERO,
        [
            running(
                "multi-user.target",
                &["docker.service", "systemd-rfkill.service"],
                Duration::from_secs(1),
            )
            .described("Multi-User System"),
            running("docker.service", &[], Duration::from_secs(1))
                .described("Docker Application Container Engine"),
            running("systemd-rfkill.service", &[], Duration::from_secs(1))
                .described("Load/Save RF Kill Switch Status"),
        ],
    )
}

pub(super) const CRYPTSETUP_MESSAGE: &str =
    "Please enter passphrase for disk Samsung SSD 980 PRO 1TB (cryptroot):";

pub(super) const PROMPT_SHOWN_AT: Duration = Duration::from_millis(12_400);
pub(super) const REQUEST_FILE: &str = "/run/systemd/ask-password/ask.cryptroot";

pub(super) fn cryptsetup_request(hint: RequestHint) -> PasswordRequest {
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

pub(super) fn explained_nvidia_failure() -> BootJobs {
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
