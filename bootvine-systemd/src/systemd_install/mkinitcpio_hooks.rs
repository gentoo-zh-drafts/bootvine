use unicode_names2_macros::named_char;

const LINE_FEED: &str = concat!(named_char!("LINE FEED"));
const HOOKS_LINE_START: &str = concat!(named_char!("LINE FEED"), "HOOKS=(");
use std::{
    collections::BTreeSet,
    fs,
    io::{self, ErrorKind},
    iter::once,
    path::PathBuf,
};

use super::{
    InitrdHookCheck, InitrdSetup, SystemdInstallError,
    health_findings::{InitramfsHook, SystemdHealthFinding},
    read_file,
};

pub(super) const MKINITCPIO_CONFIG: &str = "/etc/mkinitcpio.conf";
const MKINITCPIO_CONFIG_DIRECTORY: &str = "/etc/mkinitcpio.conf.d";
pub(super) const SYSTEMD_HOOK: &str = "systemd";
pub(super) const BOOTVINE_HOOK: &str = "sd-bootvine";

pub enum HookPlacement {
    AfterSystemd,
    BeforeSystemd,
    WithoutSystemd,
    Absent,
}

impl From<&[String]> for HookPlacement {
    fn from(hooks: &[String]) -> Self {
        let position_of = |wanted: &str| hooks.iter().position(|hook| hook == wanted);
        match (position_of(SYSTEMD_HOOK), position_of(BOOTVINE_HOOK)) {
            (_, None) => Self::Absent,
            (None, Some(_)) => Self::WithoutSystemd,
            (Some(systemd_position), Some(bootvine_position))
                if bootvine_position > systemd_position =>
            {
                Self::AfterSystemd
            }
            (Some(_), Some(_)) => Self::BeforeSystemd,
        }
    }
}

fn hook_assignments(config_text: &str) -> Vec<Vec<String>> {
    let uncommented: String = config_text
        .lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#'))
        .flat_map(|line| [LINE_FEED, line])
        .collect();
    uncommented
        .split(HOOKS_LINE_START)
        .skip(1)
        .map(|assignment| {
            assignment
                .split(')')
                .next()
                .expect("split yields at least one piece")
                .split_whitespace()
                .map(|hook| {
                    hook.trim_matches(['"', named_char!("APOSTROPHE")])
                        .to_owned()
                })
                .collect()
        })
        .collect()
}

fn configured_placement(config_texts: &[String]) -> HookPlacement {
    match config_texts
        .iter()
        .flat_map(|config_text| hook_assignments(config_text))
        .last()
    {
        Some(hooks) => HookPlacement::from(hooks.as_slice()),
        None => HookPlacement::Absent,
    }
}

fn drop_in_paths() -> Result<BTreeSet<PathBuf>, SystemdInstallError> {
    let directory_error = |source| SystemdInstallError::File {
        path: PathBuf::from(MKINITCPIO_CONFIG_DIRECTORY),
        source,
    };
    let entries = match fs::read_dir(MKINITCPIO_CONFIG_DIRECTORY) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
        listed => listed.map_err(directory_error)?,
    };
    entries
        .map(|entry| -> io::Result<Option<PathBuf>> {
            let path = entry?.path();
            Ok(path
                .extension()
                .is_some_and(|extension| extension == "conf")
                .then_some(path))
        })
        .filter_map(Result::transpose)
        .map(|path| path.map_err(directory_error))
        .collect()
}

fn config_texts() -> Result<Vec<String>, SystemdInstallError> {
    once(PathBuf::from(MKINITCPIO_CONFIG))
        .chain(drop_in_paths()?)
        .map(|path| read_file(&path))
        .collect()
}

pub(super) fn mkinitcpio_hook_check() -> Result<InitrdHookCheck, SystemdInstallError> {
    Ok(InitrdHookCheck::from(
        configured_placement(&config_texts()?),
    ))
}

impl From<HookPlacement> for InitrdHookCheck {
    fn from(placement: HookPlacement) -> Self {
        let initrd_setup = match placement {
            HookPlacement::AfterSystemd | HookPlacement::BeforeSystemd => InitrdSetup::Prepared,
            HookPlacement::Absent | HookPlacement::WithoutSystemd => InitrdSetup::Unprepared,
        };
        Self {
            finding: SystemdHealthFinding::InitramfsHook(InitramfsHook::MkinitcpioHooks(placement)),
            initrd_setup,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printed_finding(config_texts: &[&str]) -> String {
        let config_texts: Vec<String> = config_texts.iter().map(ToString::to_string).collect();
        InitrdHookCheck::from(configured_placement(&config_texts))
            .finding
            .to_string()
    }

    #[test]
    fn the_last_hooks_line_across_the_config_and_its_drop_ins_decides_the_finding() {
        let main_config = "#HOOKS=(base udev sd-bootvine)
HOOKS=(base systemd autodetect
       'sd-bootvine' block filesystems)
MODULES=()
";
        assert_eq!(
            printed_finding(&[main_config]),
            "✓ HOOKS has sd-bootvine after systemd"
        );
        assert_eq!(
            printed_finding(&[main_config, "HOOKS=(base udev)"]),
            "• HOOKS has no sd-bootvine, so the initrd is not shown
    → add sd-bootvine after systemd in HOOKS in /etc/mkinitcpio.conf, then run mkinitcpio -P"
        );
        assert_eq!(
            printed_finding(&[r#"HOOKS=(base "sd-bootvine" systemd)"#]),
            "✗ HOOKS has sd-bootvine before systemd
    → move sd-bootvine after systemd in HOOKS, then run mkinitcpio -P"
        );
        assert_eq!(
            printed_finding(&["HOOKS=(base udev sd-bootvine)"]),
            "✗ HOOKS has sd-bootvine but no systemd hook
    → bootvine needs a systemd initramfs: use the systemd hook, or remove sd-bootvine"
        );
    }
}
