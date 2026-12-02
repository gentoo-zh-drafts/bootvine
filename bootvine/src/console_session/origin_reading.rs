use std::{
    fs::{read_dir, read_link, read_to_string},
    io::ErrorKind,
    iter::once,
    path::Path,
};

use bootvine_screen::boot_model::boot_origin::{
    BootOrigin, OriginDetail, SpecialisationDetail, SystemLink, booted_generation, init_system,
    nixos_version, pretty_name, specialisation_of,
};
use rustix::system::uname;

const KERNEL_COMMAND_LINE: &str = "/proc/cmdline";
const SYSTEM_PROFILES: &str = "/nix/var/nix/profiles";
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
        .map(|version| format!("NixOS {version}"))
        .or_else(|| {
            OS_RELEASES
                .iter()
                .find_map(|path| match read_to_string(path) {
                    Err(error) if error.kind() == ErrorKind::NotFound => None,
                    contents => Some(contents.expect("os-release is readable")),
                })
                .and_then(|release| pretty_name(&release))
        });
    let generation =
        system_path.and_then(|path| booted_generation(Path::new(path), &system_links()));
    let specialisation =
        system_path.and_then(|path| specialisation_of(Path::new(path), &system_links()));
    BootOrigin {
        kernel: format!(
            "Linux {}",
            names
                .release()
                .to_str()
                .expect("the kernel release is UTF-8")
        ),
        host,
        system: system.map_or(OriginDetail::Unknown, OriginDetail::Known),
        generation: generation.map_or(OriginDetail::Unknown, OriginDetail::Known),
        specialisation: specialisation.map_or(OriginDetail::Unknown, OriginDetail::Known),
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
                .to_owned();
            Some((entry, generation))
        })
        .flat_map(|(entry, generation)| {
            let link = SystemLink {
                generation: generation.clone(),
                specialisation: SpecialisationDetail::Unknown,
                target: read_link(entry.path()).expect("system generation links are symlinks"),
            };

            let specialisation_dir = entry.path().join("specialisation");
            let specialisations = read_dir(specialisation_dir)
                .into_iter()
                .flatten()
                .map(|special| special.expect("specialisations are readable"))
                .map(|special| SystemLink {
                    generation: generation.clone(),
                    specialisation: SpecialisationDetail::Known(
                        special
                            .file_name()
                            .into_string()
                            .expect("specialisation names are UTF-8"),
                    ),
                    target: read_link(special.path()).expect("specialisation links are symlinks"),
                });

            let links: Vec<SystemLink> = once(link).chain(specialisations).collect();
            links
        })
        .collect()
}
