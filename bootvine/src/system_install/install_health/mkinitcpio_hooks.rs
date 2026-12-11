use std::{
    collections::BTreeSet,
    fs,
    io::{self, ErrorKind},
    iter::once,
    path::PathBuf,
};

use super::{InitrdHookCheck, InitrdSetup, health_findings::HealthFinding, read_file};
use crate::system_install::install_error::InstallError;

const MKINITCPIO_CONFIG: &str = "/etc/mkinitcpio.conf";
const MKINITCPIO_CONFIG_DIRECTORY: &str = "/etc/mkinitcpio.conf.d";
const SYSTEMD_HOOK: &str = "systemd";
const BOOTVINE_HOOK: &str = "sd-bootvine";

enum HookPlacement {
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
        .flat_map(|line| ["\n", line])
        .collect();
    uncommented
        .split("\nHOOKS=(")
        .skip(1)
        .map(|assignment| {
            assignment
                .split(')')
                .next()
                .expect("split yields at least one piece")
                .split_whitespace()
                .map(|hook| hook.trim_matches(['"', '\'']).to_owned())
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

fn drop_in_paths() -> Result<BTreeSet<PathBuf>, InstallError> {
    let directory_error = |source| InstallError::File {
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

fn config_texts() -> Result<Vec<String>, InstallError> {
    once(PathBuf::from(MKINITCPIO_CONFIG))
        .chain(drop_in_paths()?)
        .map(|path| read_file(&path))
        .collect()
}

pub(super) fn mkinitcpio_hook_check() -> Result<InitrdHookCheck, InstallError> {
    Ok(InitrdHookCheck::from(
        configured_placement(&config_texts()?),
    ))
}

impl From<HookPlacement> for InitrdHookCheck {
    fn from(placement: HookPlacement) -> Self {
        match placement {
            HookPlacement::AfterSystemd => InitrdHookCheck {
                finding: HealthFinding::healthy(format!(
                    "HOOKS has {BOOTVINE_HOOK} after {SYSTEMD_HOOK}"
                )),
                initrd_setup: InitrdSetup::Prepared,
            },
            HookPlacement::Absent => InitrdHookCheck {
                finding: HealthFinding::advice(
                    format!("HOOKS has no {BOOTVINE_HOOK}, so the initrd is not shown"),
                    format!(
                        "add {BOOTVINE_HOOK} after {SYSTEMD_HOOK} in HOOKS in \
                         {MKINITCPIO_CONFIG}, then run mkinitcpio -P"
                    ),
                ),
                initrd_setup: InitrdSetup::Unprepared,
            },
            HookPlacement::BeforeSystemd => InitrdHookCheck {
                finding: HealthFinding::unhealthy(
                    format!("HOOKS has {BOOTVINE_HOOK} before {SYSTEMD_HOOK}"),
                    format!(
                        "move {BOOTVINE_HOOK} after {SYSTEMD_HOOK} in HOOKS, then run mkinitcpio \
                         -P"
                    ),
                ),
                initrd_setup: InitrdSetup::Prepared,
            },
            HookPlacement::WithoutSystemd => InitrdHookCheck {
                finding: HealthFinding::unhealthy(
                    format!("HOOKS has {BOOTVINE_HOOK} but no {SYSTEMD_HOOK} hook"),
                    format!(
                        "bootvine needs a systemd initramfs: use the {SYSTEMD_HOOK} hook, or \
                         remove {BOOTVINE_HOOK}"
                    ),
                ),
                initrd_setup: InitrdSetup::Unprepared,
            },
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
        let main_config = "\
#HOOKS=(base udev sd-bootvine)
HOOKS=(base systemd autodetect
       'sd-bootvine' block filesystems)
MODULES=()
";
        assert_eq!(
            printed_finding(&[main_config]),
            "✓ HOOKS has sd-bootvine after systemd"
        );
        assert_eq!(
            printed_finding(&[main_config, "HOOKS=(base udev)\n"]),
            "• HOOKS has no sd-bootvine, so the initrd is not shown\n    → add sd-bootvine after \
             systemd in HOOKS in /etc/mkinitcpio.conf, then run mkinitcpio -P"
        );
        assert_eq!(
            printed_finding(&["HOOKS=(base \"sd-bootvine\" systemd)\n"]),
            "✗ HOOKS has sd-bootvine before systemd\n    → move sd-bootvine after systemd in \
             HOOKS, then run mkinitcpio -P"
        );
        assert_eq!(
            printed_finding(&["HOOKS=(base udev sd-bootvine)\n"]),
            "✗ HOOKS has sd-bootvine but no systemd hook\n    → bootvine needs a systemd \
             initramfs: use the systemd hook, or remove sd-bootvine"
        );
    }
}
