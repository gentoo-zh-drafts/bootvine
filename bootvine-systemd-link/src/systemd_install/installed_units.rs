use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{
    PACKAGED_BINARY_PATH, PackagedUnit, SystemdInstallError, SystemdProgram,
    health_findings::{
        SystemdHealthFinding, UnitEnabledFinding, UnitEnablement, UnitFileFinding, UnitFileState,
    },
    printed_text, read_file, systemctl_output,
};

enum UnitFragment {
    Installed(PathBuf),
    NotInstalled,
}

impl From<String> for UnitEnablement {
    fn from(reported_state: String) -> Self {
        match reported_state.as_str() {
            "enabled" | "enabled-runtime" | "linked" | "linked-runtime" => {
                Self::Enabled { reported_state }
            }
            _ => Self::NotEnabled { reported_state },
        }
    }
}

fn unit_fragment(unit_name: &str) -> Result<UnitFragment, SystemdInstallError> {
    let shown = systemctl_output(&["show", "--property=FragmentPath", "--value", unit_name])?;
    if !shown.status.success() {
        return Err(SystemdInstallError::Failed {
            program: SystemdProgram::Systemctl,
            status: shown.status,
        });
    }
    let fragment = printed_text(shown)?;
    if fragment.is_empty() {
        return Ok(UnitFragment::NotInstalled);
    }
    let fragment_path =
        fs::canonicalize(&fragment).map_err(|source| SystemdInstallError::File {
            path: PathBuf::from(&fragment),
            source,
        })?;
    Ok(UnitFragment::Installed(fragment_path))
}

fn expected_unit_contents(unit: &PackagedUnit, fragment_path: &Path) -> String {
    let prefix = fragment_path
        .ancestors()
        .nth(4)
        .expect("unit files live in <prefix>/lib/systemd/system");
    unit.contents.replace(
        PACKAGED_BINARY_PATH,
        prefix
            .join("bin/bootvine")
            .to_str()
            .expect("unit file paths are UTF-8"),
    )
}

pub(super) fn installed_unit_finding(
    unit: &PackagedUnit,
    running_version: &'static str,
) -> Result<SystemdHealthFinding, SystemdInstallError> {
    let unit_file = match unit_fragment(unit.name)? {
        UnitFragment::NotInstalled => UnitFileState::NotInstalled,
        UnitFragment::Installed(fragment_path)
            if read_file(&fragment_path)? == expected_unit_contents(unit, &fragment_path) =>
        {
            UnitFileState::MatchingRunningVersion
        }
        UnitFragment::Installed(fragment_path) => UnitFileState::Differing { fragment_path },
    };
    Ok(SystemdHealthFinding::UnitFile(UnitFileFinding {
        unit_name: unit.name,
        running_version,
        unit_file,
    }))
}

pub(super) fn enabled_unit_finding(
    unit: &PackagedUnit,
) -> Result<SystemdHealthFinding, SystemdInstallError> {
    let reported_state = printed_text(systemctl_output(&["is-enabled", unit.name])?)?;
    Ok(SystemdHealthFinding::UnitEnabled(UnitEnabledFinding {
        unit_name: unit.name,
        enablement: UnitEnablement::from(reported_state),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systemd_install::PACKAGED_UNITS;

    #[test]
    fn the_expected_unit_runs_the_binary_of_its_prefix() {
        let expected = expected_unit_contents(
            &PACKAGED_UNITS[0],
            Path::new("/nix/store/hash-bootvine/lib/systemd/system/bootvine.service"),
        );
        assert!(expected.contains("/nix/store/hash-bootvine/bin/bootvine"));
        assert!(!expected.contains(PACKAGED_BINARY_PATH));
    }
}
