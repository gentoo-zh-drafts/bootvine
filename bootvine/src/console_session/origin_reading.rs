use std::{
    fs::{read_dir, read_link, read_to_string},
    io::ErrorKind,
    iter::once,
    path::Path,
};

use bootvine_screen::boot_model::boot_origin::{
    BootOrigin, BootedGeneration, GenerationVariant, SystemLink, SystemName, booted_generation,
    init_system, nixos_version, pretty_name,
};
use rustix::system::uname;

const KERNEL_COMMAND_LINE: &str = "/proc/cmdline";
const SYSTEM_PROFILES: &str = "/nix/var/nix/profiles";
const SPECIALISATION_DIRECTORY: &str = "specialisation";
const OS_RELEASES: [&str; 2] = ["/etc/os-release", "/usr/lib/os-release"];

#[must_use]
pub fn read_boot_origin() -> BootOrigin {
    let names = uname();
    let host = names
        .nodename()
        .to_str()
        .expect("the host name is UTF-8")
        .to_owned();
    let command_line =
        read_to_string(KERNEL_COMMAND_LINE).expect("the kernel command line is readable");
    let system_path = init_system(&command_line);
    let system = system_path
        .and_then(|path| nixos_version(path, &host))
        .map(|version| SystemName::NixOs {
            version: version.to_owned(),
        })
        .or_else(|| {
            OS_RELEASES
                .iter()
                .find_map(|path| match read_to_string(path) {
                    Err(error) if error.kind() == ErrorKind::NotFound => None,
                    contents => Some(contents.expect("os-release is readable")),
                })
                .and_then(|release| pretty_name(&release))
                .map(|pretty_name| SystemName::OsRelease { pretty_name })
        })
        .unwrap_or(SystemName::Unknown);
    let generation = system_path.map_or(BootedGeneration::Unknown, |path| {
        booted_generation(Path::new(path), &system_links())
    });
    BootOrigin {
        kernel: format!(
            "Linux {}",
            names
                .release()
                .to_str()
                .expect("the kernel release is UTF-8")
        ),
        host,
        system,
        generation,
    }
}

fn system_links() -> Vec<SystemLink> {
    let entries = match read_dir(SYSTEM_PROFILES) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Vec::new(),
        listed => listed.expect("the nix system profiles are listable"),
    };
    entries
        .map(|entry| entry.expect("entries of the nix system profiles are readable"))
        .filter_map(|entry| {
            let name = entry
                .file_name()
                .into_string()
                .expect("nix profile names are UTF-8");
            let generation = name
                .strip_prefix("system-")?
                .strip_suffix("-link")?
                .parse()
                .expect("nix numbers its system generations");
            Some(SystemLink {
                generation,
                variant: GenerationVariant::Base,
                target: read_link(entry.path()).expect("system generation links are symlinks"),
            })
        })
        .flat_map(|base_link| {
            let specialisation_entries =
                match read_dir(base_link.target.join(SPECIALISATION_DIRECTORY)) {
                    Err(error) if error.kind() == ErrorKind::NotFound => None,
                    listed => {
                        Some(listed.expect("the specialisations of a generation are listable"))
                    }
                };
            let generation = base_link.generation;
            let specialisation_links =
                specialisation_entries
                    .into_iter()
                    .flatten()
                    .map(move |specialisation_entry| {
                        let specialisation_entry = specialisation_entry
                            .expect("entries of the specialisations are readable");
                        SystemLink {
                            generation,
                            variant: GenerationVariant::Specialisation(
                                specialisation_entry
                                    .file_name()
                                    .into_string()
                                    .expect("specialisation names are UTF-8"),
                            ),
                            target: read_link(specialisation_entry.path())
                                .expect("specialisation links are symlinks"),
                        }
                    });
            once(base_link).chain(specialisation_links)
        })
        .collect()
}
