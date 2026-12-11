use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    process,
};

use tracing::warn;

use super::{
    SystemdInstallError, SystemdProgram,
    health_findings::{InitramfsConsole, SystemdHealthFinding},
    run_program,
};

const UNIT_DIRECTORIES_IN_INITRAMFS: [&str; 2] = ["usr/lib/systemd/system", "etc/systemd/system"];
const BOOT_UNIT_IN_INITRAMFS: &str = "usr/lib/systemd/system/bootvine.service";

enum ConsoleUse {
    ReadsConsole,
    LeavesConsole,
}

fn unit_setting<'unit>(unit_text: &'unit str, key: &str) -> Option<&'unit str> {
    unit_text
        .lines()
        .filter_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='))
        .next_back()
}

fn console_use(unit_text: &str) -> ConsoleUse {
    let reads_terminal = unit_setting(unit_text, "StandardInput")
        .is_some_and(|standard_input| standard_input.starts_with("tty"));
    let on_console = unit_setting(unit_text, "TTYPath")
        .is_none_or(|terminal_path| terminal_path == "/dev/console");
    if reads_terminal && on_console {
        ConsoleUse::ReadsConsole
    } else {
        ConsoleUse::LeavesConsole
    }
}

fn units_ordered_around(unit_text: &str) -> BTreeSet<String> {
    unit_text
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            line.strip_prefix("After=")
                .or_else(|| line.strip_prefix("Conflicts="))
        })
        .flat_map(str::split_whitespace)
        .map(str::to_owned)
        .collect()
}

fn console_unit_name(unit_path: &Path) -> io::Result<Option<String>> {
    if !fs::symlink_metadata(unit_path)?.is_file()
        || unit_path
            .extension()
            .is_none_or(|extension| extension != "service")
    {
        return Ok(None);
    }
    Ok(match console_use(&fs::read_to_string(unit_path)?) {
        ConsoleUse::ReadsConsole => Some(
            unit_path
                .file_name()
                .expect("listed unit files have names")
                .to_str()
                .expect("unit names are UTF-8")
                .to_owned(),
        ),
        ConsoleUse::LeavesConsole => None,
    })
}

fn console_units_in(unit_directory: &Path) -> io::Result<BTreeSet<String>> {
    let entries = match fs::read_dir(unit_directory) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
        listed => listed?,
    };
    entries
        .map(|entry| console_unit_name(&entry?.path()))
        .filter_map(Result::transpose)
        .collect()
}

fn console_finding_for(unpacked_initramfs: &Path) -> io::Result<SystemdHealthFinding> {
    let packed_unit = match fs::read_to_string(unpacked_initramfs.join(BOOT_UNIT_IN_INITRAMFS)) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(SystemdHealthFinding::InitramfsConsole(
                InitramfsConsole::WithoutBootvine,
            ));
        }
        read => read?,
    };
    let ordered_units = units_ordered_around(&packed_unit);
    let console_units = UNIT_DIRECTORIES_IN_INITRAMFS
        .iter()
        .map(|unit_directory| console_units_in(&unpacked_initramfs.join(unit_directory)))
        .collect::<io::Result<Vec<_>>>()?;
    let blocked_units: BTreeSet<_> = console_units
        .into_iter()
        .flatten()
        .filter(|console_unit| !ordered_units.contains(console_unit))
        .collect();
    if blocked_units.is_empty() {
        return Ok(SystemdHealthFinding::InitramfsConsole(
            InitramfsConsole::ConsoleUnitsOrdered,
        ));
    }
    Ok(SystemdHealthFinding::InitramfsConsole(
        InitramfsConsole::ConsoleUnitsBlocked {
            blocked_units: blocked_units.into_iter().collect(),
        },
    ))
}

fn unpacked_console_finding(
    unpacked_initramfs: &Path,
) -> Result<SystemdHealthFinding, SystemdInstallError> {
    run_program(SystemdProgram::Lsinitrd, |command| {
        command.arg("--unpack").current_dir(unpacked_initramfs)
    })?;
    console_finding_for(unpacked_initramfs).map_err(|source| SystemdInstallError::File {
        path: unpacked_initramfs.to_owned(),
        source,
    })
}

pub(super) fn initramfs_console_finding() -> Result<SystemdHealthFinding, SystemdInstallError> {
    let unpacked_initramfs: PathBuf =
        env::temp_dir().join(format!("bootvine-health-{}", process::id()));
    let directory_error = |source| SystemdInstallError::File {
        path: unpacked_initramfs.clone(),
        source,
    };
    fs::create_dir_all(&unpacked_initramfs).map_err(directory_error)?;
    let console_finding = unpacked_console_finding(&unpacked_initramfs);
    let removed = fs::remove_dir_all(&unpacked_initramfs).map_err(directory_error);
    match console_finding {
        Err(finding_error) => {
            let _removed = removed
                .inspect_err(|error| {
                    warn!(error = %error, "could not remove the unpacked initramfs after the check failed");
                })
                .ok();
            Err(finding_error)
        }
        Ok(console_finding) => removed.map(|()| console_finding),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systemd_install::PACKAGED_UNITS;

    #[test]
    fn the_shipped_unit_starts_after_the_known_console_units() {
        let ordered_units = units_ordered_around(PACKAGED_UNITS[0].contents);
        [
            "dracut-cmdline-ask.service",
            "breakpoint-pre-udev.service",
            "emergency.service",
            "rescue.service",
            "dracut-emergency.service",
        ]
        .iter()
        .for_each(|console_unit| assert!(ordered_units.contains(*console_unit), "{console_unit}"));
    }
}
