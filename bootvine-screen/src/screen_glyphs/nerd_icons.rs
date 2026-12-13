use crate::boot_model::{UnitKind, boot_origin::OriginRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NerdIcons {
    Covered,
    Missing,
}

const HOST_ICON: &str = "\u{f108} ";
const NIXOS_ICON: &str = "\u{f313} ";
const LINUX_ICON: &str = "\u{f17c} ";
const GENERATION_ICON: &str = "\u{f417} ";
const KERNEL_ICON: &str = "\u{f31a} ";
const RUNNING_ICON: &str = "\u{f04b} ";
const WAITING_ICON: &str = "\u{f252} ";
const LOCK_ICON: &str = "\u{f023} ";
const SOCKET_ICON: &str = "\u{f1e6} ";
const MOUNT_ICON: &str = "\u{f07b} ";
const AUTOMOUNT_ICON: &str = "\u{f07c} ";
const DEVICE_ICON: &str = "\u{f0a0} ";
const SWAP_ICON: &str = "\u{f04e1} ";
const PATH_ICON: &str = "\u{f15b} ";
const TIMER_ICON: &str = "\u{f017} ";
const SLICE_ICON: &str = "\u{f0e8} ";
const ALL_ICONS: [&str; 16] = [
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
];

impl NerdIcons {
    fn shown(self, icon: &'static str) -> &'static str {
        match self {
            Self::Covered => icon,
            Self::Missing => "",
        }
    }

    #[must_use]
    pub fn origin_icon(self, role: OriginRole, text: &str) -> &'static str {
        self.shown(match role {
            OriginRole::Host => HOST_ICON,
            OriginRole::System if text.starts_with("NixOS") => NIXOS_ICON,
            OriginRole::System => LINUX_ICON,
            OriginRole::Generation => GENERATION_ICON,
            OriginRole::Kernel => KERNEL_ICON,
        })
    }

    #[must_use]
    pub fn running_icon(self) -> &'static str {
        self.shown(RUNNING_ICON)
    }

    #[must_use]
    pub fn waiting_icon(self) -> &'static str {
        self.shown(WAITING_ICON)
    }

    #[must_use]
    pub fn lock_icon(self) -> &'static str {
        self.shown(LOCK_ICON)
    }

    #[must_use]
    pub fn kind_icon(self, kind: UnitKind) -> &'static str {
        self.shown(match kind {
            UnitKind::Service | UnitKind::Target | UnitKind::Other => "",
            UnitKind::Socket => SOCKET_ICON,
            UnitKind::Mount => MOUNT_ICON,
            UnitKind::Automount => AUTOMOUNT_ICON,
            UnitKind::Device => DEVICE_ICON,
            UnitKind::Swap => SWAP_ICON,
            UnitKind::Path => PATH_ICON,
            UnitKind::Timer => TIMER_ICON,
            UnitKind::Slice | UnitKind::Scope => SLICE_ICON,
        })
    }

    pub(super) fn drawn_symbols(self) -> impl Iterator<Item = char> {
        let icons: &[&str] = match self {
            Self::Covered => &ALL_ICONS,
            Self::Missing => &[],
        };
        icons.iter().flat_map(|icon| icon.chars())
    }
}
