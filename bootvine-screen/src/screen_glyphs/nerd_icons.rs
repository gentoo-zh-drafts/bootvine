use nf_icons::nf;

use crate::boot_model::{UnitKind, boot_origin::OriginRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NerdIcons {
    Covered,
    Missing,
}

const HOST_ICON: &str = nf!("nf-fa-desktop");
const NIXOS_ICON: &str = nf!("nf-linux-nixos");
const LINUX_ICON: &str = nf!("nf-fa-linux");
const GENERATION_ICON: &str = nf!("nf-oct-git_commit");
const KERNEL_ICON: &str = nf!("nf-linux-tux");
const RUNNING_ICON: &str = nf!("nf-fa-play");
const WAITING_ICON: &str = nf!("nf-fa-hourglass_half");
const LOCK_ICON: &str = nf!("nf-fa-lock");
const SOCKET_ICON: &str = nf!("nf-fa-plug");
const MOUNT_ICON: &str = nf!("nf-fa-folder");
const AUTOMOUNT_ICON: &str = nf!("nf-fa-folder_open");
const DEVICE_ICON: &str = nf!("nf-fa-hard_drive");
const SWAP_ICON: &str = nf!("nf-md-swap_horizontal");
const PATH_ICON: &str = nf!("nf-fa-file");
const TIMER_ICON: &str = nf!("nf-fa-clock");
const SLICE_ICON: &str = nf!("nf-fa-sitemap");
const SERVICE_ICON: &str = nf!("nf-fa-gear");
const TARGET_ICON: &str = nf!("nf-fa-bullseye");
const SCOPE_ICON: &str = nf!("nf-fa-cube");
const ALL_ICONS: [&str; 19] = [
    HOST_ICON,
    NIXOS_ICON,
    LINUX_ICON,
    GENERATION_ICON,
    KERNEL_ICON,
    RUNNING_ICON,
    WAITING_ICON,
    LOCK_ICON,
    SOCKET_ICON,
    MOUNT_ICON,
    AUTOMOUNT_ICON,
    DEVICE_ICON,
    SWAP_ICON,
    PATH_ICON,
    TIMER_ICON,
    SLICE_ICON,
    SERVICE_ICON,
    TARGET_ICON,
    SCOPE_ICON,
];

impl NerdIcons {
    fn shown(self, icon: &str) -> String {
        match self {
            Self::Covered => format!("{icon} "),
            Self::Missing => String::new(),
        }
    }

    #[must_use]
    pub fn origin_icon(self, role: OriginRole, text: &str) -> String {
        self.shown(match role {
            OriginRole::Host => HOST_ICON,
            OriginRole::System if text.starts_with("NixOS") => NIXOS_ICON,
            OriginRole::System => LINUX_ICON,
            OriginRole::Generation => GENERATION_ICON,
            OriginRole::Kernel => KERNEL_ICON,
        })
    }

    #[must_use]
    pub fn running_icon(self) -> String {
        self.shown(RUNNING_ICON)
    }

    #[must_use]
    pub fn waiting_icon(self) -> String {
        self.shown(WAITING_ICON)
    }

    #[must_use]
    pub fn lock_icon(self) -> String {
        self.shown(LOCK_ICON)
    }

    #[must_use]
    pub fn kind_icon(self, kind: UnitKind) -> String {
        match kind {
            UnitKind::Other => String::new(),
            UnitKind::Service => self.shown(SERVICE_ICON),
            UnitKind::Target => self.shown(TARGET_ICON),
            UnitKind::Socket => self.shown(SOCKET_ICON),
            UnitKind::Mount => self.shown(MOUNT_ICON),
            UnitKind::Automount => self.shown(AUTOMOUNT_ICON),
            UnitKind::Device => self.shown(DEVICE_ICON),
            UnitKind::Swap => self.shown(SWAP_ICON),
            UnitKind::Path => self.shown(PATH_ICON),
            UnitKind::Timer => self.shown(TIMER_ICON),
            UnitKind::Slice => self.shown(SLICE_ICON),
            UnitKind::Scope => self.shown(SCOPE_ICON),
        }
    }

    pub(super) fn drawn_symbols(self) -> impl Iterator<Item = char> {
        let icons: &[&str] = match self {
            Self::Covered => &ALL_ICONS,
            Self::Missing => &[],
        };
        icons.iter().flat_map(|icon| icon.chars())
    }
}
