use std::{collections::HashSet, fs, io, mem, os::fd::BorrowedFd, rc::Rc};

use bootvine_screen::{
    boot_view::console_palette::{ConsoleLook, ConsolePalette},
    screen_components::console_claim::{KernelLevel, OwnTerminalPlacement},
    screen_settings::font_glyphs::Glyphs,
};
use rustix::{
    io::Errno,
    stdio::stdin,
    termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr, ttyname},
};
use tracing::{info, warn};

use crate::console_session::virtual_console_ioctls::{
    activate_virtual_console, active_virtual_console, console_unicode_pairs,
};

const VIRTUAL_TERMINAL_PREFIX: &str = "/dev/tty";
pub(crate) const KERNEL_PRINTK: &str = "/proc/sys/kernel/printk";
const ALERTS_ONLY: &str = "1";
const HIGHEST_LOW_GLYPH: u16 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StdinTerminal {
    VirtualConsole(u16),
    OtherTerminal,
    NotATerminal,
}

impl TryFrom<BorrowedFd<'_>> for StdinTerminal {
    type Error = Errno;

    fn try_from(terminal: BorrowedFd<'_>) -> Result<Self, Errno> {
        let device = match ttyname(terminal, Vec::new()) {
            Err(Errno::NOTTY) => return Ok(Self::NotATerminal),
            named => named?,
        };
        let device = device.to_str().expect("terminal device names are ASCII");
        let Some(digits) = device
            .strip_prefix(VIRTUAL_TERMINAL_PREFIX)
            .filter(|digits| {
                !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
            })
        else {
            return Ok(Self::OtherTerminal);
        };
        Ok(
            match digits
                .parse()
                .expect("virtual console numbers fit in sixteen bits")
            {
                0 => Self::OtherTerminal,
                number => Self::VirtualConsole(number),
            },
        )
    }
}

pub(super) struct QuietKernelConsole {
    previous_level: String,
}

pub(super) enum KernelConsole {
    Quieted(QuietKernelConsole),
    LeftAsIs,
}

pub(crate) fn console_level() -> io::Result<String> {
    let levels = fs::read_to_string(KERNEL_PRINTK)?;
    Ok(levels
        .split_whitespace()
        .next()
        .expect("printk lists the console log levels")
        .to_owned())
}

impl QuietKernelConsole {
    fn take() -> io::Result<Self> {
        let previous_level = console_level()?;
        fs::write(KERNEL_PRINTK, ALERTS_ONLY)?;
        Ok(Self { previous_level })
    }

    fn keep_quiet(&mut self) {
        let level = console_level().expect("printk stays readable once bootvine quieted it");
        if level == ALERTS_ONLY {
            return;
        }
        fs::write(KERNEL_PRINTK, ALERTS_ONLY)
            .expect("printk stays writable once bootvine quieted it");
        self.previous_level = level;
    }
}

impl KernelConsole {
    pub(super) fn quiet() -> Self {
        match QuietKernelConsole::take() {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Self::LeftAsIs,
            taken => {
                Self::Quieted(taken.expect("the kernel console level is readable and writable"))
            }
        }
    }

    pub(super) fn keep_quiet(&mut self) {
        match self {
            Self::Quieted(quiet) => quiet.keep_quiet(),
            Self::LeftAsIs => {}
        }
    }

    pub(super) fn level(&self) -> KernelLevel {
        match self {
            Self::Quieted(_)
                if console_level().expect("printk stays readable once bootvine quieted it")
                    == ALERTS_ONLY =>
            {
                KernelLevel::Quiet
            }
            Self::Quieted(_) => KernelLevel::Raised,
            Self::LeftAsIs => KernelLevel::Untouched,
        }
    }
}

impl Drop for QuietKernelConsole {
    fn drop(&mut self) {
        if let Err(error) = fs::write(KERNEL_PRINTK, &self.previous_level) {
            warn!(error = %error, level = %self.previous_level, "could not restore the kernel console level");
        }
    }
}

struct LoadedFont {
    characters: HashSet<char>,
    palette: ConsolePalette,
}

enum ConsoleFont {
    Mapped(LoadedFont),
    Unmapped,
}

pub(super) fn console_look(terminal: StdinTerminal, hosted_look: ConsoleLook) -> ConsoleLook {
    let StdinTerminal::VirtualConsole(_) = terminal else {
        return hosted_look;
    };
    match loaded_font().expect("the font of bootvine's own virtual console is readable") {
        ConsoleFont::Mapped(font) => ConsoleLook {
            glyph_table: Rc::new(Glyphs::fitting(|symbol| {
                symbol.is_ascii() || font.characters.contains(&symbol)
            })),
            console_palette: font.palette,
        },
        ConsoleFont::Unmapped => ConsoleLook {
            glyph_table: Rc::new(Glyphs::default()),
            console_palette: ConsolePalette::SixteenColorVt,
        },
    }
}

fn loaded_font() -> Result<ConsoleFont, Errno> {
    let unicode_pairs = console_unicode_pairs()?;
    if unicode_pairs.is_empty() {
        return Ok(ConsoleFont::Unmapped);
    }
    Ok(ConsoleFont::Mapped(LoadedFont {
        characters: unicode_pairs
            .iter()
            .filter_map(|pair| char::from_u32(u32::from(pair.unicode)))
            .collect(),
        palette: if unicode_pairs
            .iter()
            .any(|pair| pair.font_position > HIGHEST_LOW_GLYPH)
        {
            ConsolePalette::EightColorVt
        } else {
            ConsolePalette::SixteenColorVt
        },
    }))
}

pub(super) struct ForegroundVt {
    own: u16,
    previous: u16,
}

pub(super) enum HeldTerminal {
    Holding(ForegroundVt),
    Hosted,
    StayingBehind,
}

impl ForegroundVt {
    fn take(own: u16) -> Result<Self, Errno> {
        let previous = active_virtual_console()?;
        if previous != own {
            activate_virtual_console(own)?;
        }
        Ok(Self { own, previous })
    }

    pub(super) fn insist(&self) -> OwnTerminalPlacement {
        if active_virtual_console().expect("bootvine's own virtual console answers VT_GETSTATE")
            == self.own
        {
            return OwnTerminalPlacement::InFront;
        }
        activate_virtual_console(self.own)
            .expect("bootvine switched to its own virtual console before");
        OwnTerminalPlacement::Behind
    }

    fn stay_switched(self) {
        mem::forget(self);
    }
}

pub(super) fn keep_raw_mode() {
    let mut terminal_mode =
        tcgetattr(stdin()).expect("bootvine's own virtual console reports its mode");
    if terminal_mode.local_modes.contains(LocalModes::ICANON) {
        info!("the terminal fell back to line mode, making it raw again");
        terminal_mode.make_raw();
        tcsetattr(stdin(), OptionalActions::Now, &terminal_mode)
            .expect("bootvine's own virtual console accepts raw mode");
    }
}

impl HeldTerminal {
    pub(super) fn take(terminal: StdinTerminal) -> Self {
        let own = match terminal {
            StdinTerminal::VirtualConsole(own) => own,
            StdinTerminal::OtherTerminal => return Self::Hosted,
            StdinTerminal::NotATerminal => return Self::StayingBehind,
        };
        match ForegroundVt::take(own) {
            Err(Errno::PERM | Errno::ACCESS) => Self::StayingBehind,
            taken => Self::Holding(taken.expect("bootvine can switch to its own virtual console")),
        }
    }

    pub(super) fn stay_switched(&mut self) {
        if !matches!(self, Self::Holding(_)) {
            return;
        }
        if let Self::Holding(foreground) = mem::replace(self, Self::StayingBehind) {
            foreground.stay_switched();
        }
    }
}

impl Drop for ForegroundVt {
    fn drop(&mut self) {
        if let Err(error) = activate_virtual_console(self.previous) {
            warn!(error = %error, vt = self.previous, "could not switch back to the previous virtual console");
        }
    }
}

pub(crate) fn bring_own_terminal_forward() -> Result<(), Errno> {
    let StdinTerminal::VirtualConsole(own) = StdinTerminal::try_from(stdin())? else {
        return Ok(());
    };
    if active_virtual_console()? != own {
        activate_virtual_console(own)?;
    }
    Ok(())
}
