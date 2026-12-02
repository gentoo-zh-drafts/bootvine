use std::{
    iter::once,
    path::{Path, PathBuf},
};

const NIXOS_SYSTEM: &str = "nixos-system-";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BootOrigin {
    pub host: String,
    pub system: OriginDetail,
    pub generation: OriginDetail,
    pub specialisation: OriginDetail,
    pub kernel: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum OriginDetail {
    Known(String),
    #[default]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SpecialisationDetail {
    Known(String),
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginRole {
    Host,
    System,
    Generation,
    Kernel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginPart {
    pub role: OriginRole,
    pub text: String,
}

impl BootOrigin {
    #[must_use]
    pub fn parts(&self) -> Vec<OriginPart> {
        let system = match &self.system {
            OriginDetail::Known(system) => vec![OriginPart {
                role: OriginRole::System,
                text: system.clone(),
            }],
            OriginDetail::Unknown => Vec::new(),
        };
        let specialisation = match &self.specialisation {
            OriginDetail::Known(special) => format!(" ({special})"),
            OriginDetail::Unknown => String::new(),
        };
        let generation = match &self.generation {
            OriginDetail::Known(generation) => vec![OriginPart {
                role: OriginRole::Generation,
                text: format!("generation {generation}{specialisation}"),
            }],
            OriginDetail::Unknown => Vec::new(),
        };
        once(OriginPart {
            role: OriginRole::Host,
            text: self.host.clone(),
        })
        .chain(system)
        .chain(generation)
        .chain(once(OriginPart {
            role: OriginRole::Kernel,
            text: self.kernel.clone(),
        }))
        .collect()
    }
}

#[must_use]
pub fn init_system(command_line: &str) -> Option<&str> {
    command_line
        .split_whitespace()
        .find_map(|argument| argument.strip_prefix("init="))
        .and_then(|init| init.strip_suffix("/init"))
}

#[must_use]
pub fn nixos_version<'a>(system_path: &'a str, host: &str) -> Option<&'a str> {
    let (_, name) = system_path.rsplit_once('/')?;
    let (_, rest) = name.split_once('-')?;
    rest.strip_prefix(NIXOS_SYSTEM)?
        .strip_prefix(host)?
        .strip_prefix('-')
}

#[must_use]
pub fn pretty_name(os_release: &str) -> Option<String> {
    os_release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|value| value.trim_matches('"').to_owned())
}

pub struct SystemLink {
    pub generation: String,
    pub specialisation: SpecialisationDetail,
    pub target: PathBuf,
}

#[must_use]
pub fn booted_generation(system_path: &Path, links: &[SystemLink]) -> Option<String> {
    links
        .iter()
        .find(|link| link.target == system_path)
        .map(|link| link.generation.clone())
}

#[must_use]
pub fn specialisation_of(system_path: &Path, links: &[SystemLink]) -> Option<String> {
    links
        .iter()
        .find(|link| link.target == system_path)
        .and_then(|link| match &link.specialisation {
            SpecialisationDetail::Known(name) => Some(name.clone()),
            SpecialisationDetail::Unknown => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMAND_LINE: &str = "initrd=\\EFI\\nixos\\x-initrd.efi \
                                init=/nix/store/\
                                av1146s7ayap8zgrpindi641v1fmdxsf-nixos-system-ryzen-26.11.\
                                20261007.39ad350/init panic=10 root=fstab";

    #[test]
    fn the_nixos_version_comes_from_the_init_on_the_command_line() {
        let system = init_system(COMMAND_LINE).expect("init system");
        assert_eq!(
            nixos_version(system, "ryzen"),
            Some("26.11.20261007.39ad350")
        );
        assert_eq!(nixos_version(system, "other-host"), None);
    }

    #[test]
    fn the_generation_is_the_profile_link_to_the_booted_system() {
        let system = init_system(COMMAND_LINE).expect("init system");
        let links = [
            SystemLink {
                generation: "2770".to_owned(),
                specialisation: SpecialisationDetail::Unknown,
                target: "/nix/store/x43q-nixos-system-ryzen-26.11".into(),
            },
            SystemLink {
                generation: "2771".to_owned(),
                specialisation: SpecialisationDetail::Unknown,
                target: system.into(),
            },
        ];
        assert_eq!(
            booted_generation(Path::new(system), &links),
            Some("2771".to_owned())
        );
        assert_eq!(booted_generation(Path::new(system), &links[..1]), None);
    }

    #[test]
    fn other_distributions_use_their_pretty_name() {
        assert_eq!(
            pretty_name("NAME=Arch\nPRETTY_NAME=\"Arch Linux\"\n"),
            Some("Arch Linux".to_owned())
        );
    }

    #[test]
    fn unknown_parts_are_left_out() {
        let origin = BootOrigin {
            host: "ryzen".to_owned(),
            system: OriginDetail::Known("NixOS 26.11".to_owned()),
            generation: OriginDetail::Unknown,
            specialisation: OriginDetail::Unknown,
            kernel: "Linux 7.2.9".to_owned(),
        };
        let part_texts: Vec<String> = origin.parts().into_iter().map(|part| part.text).collect();
        assert_eq!(part_texts, ["ryzen", "NixOS 26.11", "Linux 7.2.9"]);
    }
}
