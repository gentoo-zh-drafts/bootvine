use std::{
    iter::once,
    path::{Path, PathBuf},
};

const NIXOS_SYSTEM: &str = "nixos-system-";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BootOrigin {
    pub host: String,
    pub system: SystemName,
    pub generation: BootedGeneration,
    pub kernel: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SystemName {
    NixOs {
        version: String,
    },
    OsRelease {
        pretty_name: String,
    },
    #[default]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BootedGeneration {
    Known {
        number: u32,
        variant: GenerationVariant,
    },
    #[default]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GenerationVariant {
    Specialisation(String),
    Base,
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
            SystemName::NixOs { version } => vec![OriginPart {
                role: OriginRole::System,
                text: format!("NixOS {version}"),
            }],
            SystemName::OsRelease { pretty_name } => vec![OriginPart {
                role: OriginRole::System,
                text: pretty_name.clone(),
            }],
            SystemName::Unknown => Vec::new(),
        };
        let generation = match &self.generation {
            BootedGeneration::Known {
                number,
                variant: GenerationVariant::Base,
            } => vec![OriginPart {
                role: OriginRole::Generation,
                text: format!("generation {number}"),
            }],
            BootedGeneration::Known {
                number,
                variant: GenerationVariant::Specialisation(specialisation_name),
            } => vec![OriginPart {
                role: OriginRole::Generation,
                text: format!("generation {number} ({specialisation_name})"),
            }],
            BootedGeneration::Unknown => Vec::new(),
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
        .rev()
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

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct SystemLink {
    pub generation: u32,
    pub variant: GenerationVariant,
    pub target: PathBuf,
}

#[must_use]
pub fn booted_generation(system_path: &Path, system_links: &[SystemLink]) -> BootedGeneration {
    system_links
        .iter()
        .filter(|system_link| system_link.target == system_path)
        .max()
        .map_or(BootedGeneration::Unknown, |system_link| {
            BootedGeneration::Known {
                number: system_link.generation,
                variant: system_link.variant.clone(),
            }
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
    fn the_last_init_on_the_command_line_is_the_booted_one() {
        let command_line = format!(
            "{COMMAND_LINE} init=/nix/store/k2b8-nixos-system-ryzen-26.11.20261007.39ad350/init"
        );
        assert_eq!(
            init_system(&command_line),
            Some("/nix/store/k2b8-nixos-system-ryzen-26.11.20261007.39ad350")
        );
    }

    #[test]
    fn the_generation_is_the_profile_link_to_the_booted_system() {
        let system = init_system(COMMAND_LINE).expect("init system");
        let system_links = [
            SystemLink {
                generation: 2770,
                variant: GenerationVariant::Base,
                target: "/nix/store/x43q-nixos-system-ryzen-26.11".into(),
            },
            SystemLink {
                generation: 2771,
                variant: GenerationVariant::Base,
                target: system.into(),
            },
        ];
        assert_eq!(
            booted_generation(Path::new(system), &system_links),
            BootedGeneration::Known {
                number: 2771,
                variant: GenerationVariant::Base,
            }
        );
        assert_eq!(
            booted_generation(Path::new(system), &system_links[..1]),
            BootedGeneration::Unknown
        );
    }

    #[test]
    fn a_booted_specialisation_shows_next_to_its_newest_generation() {
        let system = init_system(COMMAND_LINE).expect("init system");
        let specialisation_link = |generation| SystemLink {
            generation,
            variant: GenerationVariant::Specialisation("performance".to_owned()),
            target: system.into(),
        };
        let system_links = [
            specialisation_link(2770),
            specialisation_link(2771),
            SystemLink {
                generation: 2771,
                variant: GenerationVariant::Base,
                target: "/nix/store/x43q-nixos-system-ryzen-26.11".into(),
            },
        ];
        let origin = BootOrigin {
            host: "ryzen".to_owned(),
            system: SystemName::NixOs {
                version: "26.11".to_owned(),
            },
            generation: booted_generation(Path::new(system), &system_links),
            kernel: "Linux 7.2.9".to_owned(),
        };
        let part_texts: Vec<String> = origin.parts().into_iter().map(|part| part.text).collect();
        assert_eq!(
            part_texts,
            [
                "ryzen",
                "NixOS 26.11",
                "generation 2771 (performance)",
                "Linux 7.2.9"
            ]
        );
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
            system: SystemName::NixOs {
                version: "26.11".to_owned(),
            },
            generation: BootedGeneration::Unknown,
            kernel: "Linux 7.2.9".to_owned(),
        };
        let part_texts: Vec<String> = origin.parts().into_iter().map(|part| part.text).collect();
        assert_eq!(part_texts, ["ryzen", "NixOS 26.11", "Linux 7.2.9"]);
    }
}
