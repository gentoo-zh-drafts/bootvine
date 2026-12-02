use std::{
    env,
    ffi::OsString,
    fs::{self, Permissions},
    io::{self, ErrorKind},
    iter::once,
    os::unix::fs::PermissionsExt,
    path::{Component, Path, PathBuf},
    process::Command,
};

use clap::{Args, ValueEnum};
use rustix::process::geteuid;

use crate::{
    console_session::service_manager::OPENRC_RUNLEVEL_FILE,
    system_install::install_error::{InstallError, InstallProgram},
};

pub(super) const DRACUT_MODULE_DIR: &str = "/usr/lib/dracut/modules.d/90bootvine";
const DRACUT_CONF: &str = "/etc/dracut.conf.d/bootvine.conf";
pub(super) const MKINITCPIO_HOOK: &str = "/usr/lib/initcpio/install/sd-bootvine";
pub(super) const PACKAGED_BINARY_PATH: &str = "/usr/bin/bootvine";

pub(super) struct PackagedUnit {
    pub(super) name: &'static str,
    pub(super) contents: &'static str,
}

pub(super) const PACKAGED_UNITS: [PackagedUnit; 2] = [
    PackagedUnit {
        name: "bootvine.service",
        contents: include_str!("../../system-files/systemd/bootvine.service"),
    },
    PackagedUnit {
        name: "bootvine-shutdown.service",
        contents: include_str!("../../system-files/systemd/bootvine-shutdown.service"),
    },
];
const RESUME_DROP_IN_DIR: &str = "systemd-hibernate-resume.service.d";
const RESUME_DROP_IN: PackagedUnit = PackagedUnit {
    name: "systemd-hibernate-resume.service.d/bootvine.conf",
    contents: include_str!(
        "../../system-files/systemd/systemd-hibernate-resume.service.d/bootvine.conf"
    ),
};
const DRACUT_MODULE_SETUP: &str =
    include_str!("../../system-files/dracut/90bootvine/module-setup.sh");
const MKINITCPIO_INSTALL_HOOK: &str =
    include_str!("../../system-files/mkinitcpio/install/sd-bootvine");
const INITRD_GENERATORS: [InitrdGenerator; 2] =
    [InitrdGenerator::Dracut, InitrdGenerator::Mkinitcpio];
pub(super) const OPENRC_SCRIPT: PackagedUnit = PackagedUnit {
    name: "/etc/init.d/bootvine",
    contents: include_str!("../../system-files/openrc/bootvine"),
};
pub(super) const OPENRC_SERVICE: &str = "bootvine";
pub(super) const OPENRC_RUNLEVEL: &str = "sysinit";

#[derive(Args)]
pub struct InstallTarget {
    #[arg(
        long,
        default_value = "/usr",
        help = "Prefix for bin/bootvine and lib/systemd/system"
    )]
    prefix: String,
    #[arg(
        long,
        help = "Stage the files under this directory instead of /; skips sudo and systemctl"
    )]
    destdir: Option<PathBuf>,
    #[arg(
        long,
        value_enum,
        default_value_t = ManagerChoice::Detect,
        help = "Service manager to install for"
    )]
    service_manager: ManagerChoice,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ManagerChoice {
    Detect,
    Systemd,
    Openrc,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum InstalledManager {
    Systemd,
    Openrc,
}

#[derive(Args)]
pub struct InstallOptions {
    #[command(flatten)]
    target: InstallTarget,
    #[arg(
        long,
        value_enum,
        default_value_t = InitrdGenerator::None,
        help = "Also install the hook that adds bootvine to this initramfs generator"
    )]
    initrd: InitrdGenerator,
    #[arg(
        long = "no-enable",
        num_args = 0,
        default_value = "enable",
        default_missing_value = "leave-disabled",
        hide_default_value = true,
        hide_possible_values = true,
        help = "Leave the units disabled"
    )]
    activation: UnitActivation,
}

#[derive(Args)]
pub struct UninstallOptions {
    #[command(flatten)]
    target: InstallTarget,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum InitrdGenerator {
    None,
    Dracut,
    Mkinitcpio,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum UnitActivation {
    Enable,
    LeaveDisabled,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InstallRoot<'target> {
    LiveSystem,
    Staged(&'target Path),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InstallPrivilege {
    NeedsSudo,
    Sufficient,
}

pub(super) fn running_manager() -> InstalledManager {
    if Path::new(OPENRC_RUNLEVEL_FILE).is_file() {
        InstalledManager::Openrc
    } else {
        InstalledManager::Systemd
    }
}

pub(super) struct InstalledFile {
    pub(super) destination: PathBuf,
    contents: Vec<u8>,
    mode: u32,
}

impl InstallTarget {
    fn root(&self) -> InstallRoot<'_> {
        match &self.destdir {
            Some(root) => InstallRoot::Staged(root),
            None => InstallRoot::LiveSystem,
        }
    }

    fn staged(&self, path: &Path) -> PathBuf {
        match self.root() {
            InstallRoot::Staged(root) => root
                .components()
                .chain(
                    path.components()
                        .filter(|component| *component != Component::RootDir),
                )
                .collect(),
            InstallRoot::LiveSystem => path.to_owned(),
        }
    }

    fn privilege(&self) -> InstallPrivilege {
        match self.root() {
            InstallRoot::LiveSystem if !geteuid().is_root() => InstallPrivilege::NeedsSudo,
            InstallRoot::LiveSystem | InstallRoot::Staged(_) => InstallPrivilege::Sufficient,
        }
    }

    fn installed_manager(&self) -> InstalledManager {
        match self.service_manager {
            ManagerChoice::Openrc => InstalledManager::Openrc,
            ManagerChoice::Systemd => InstalledManager::Systemd,
            ManagerChoice::Detect => running_manager(),
        }
    }

    fn binary_path(&self) -> String {
        format!("{}/bin/bootvine", self.prefix.trim_end_matches('/'))
    }

    fn unit_path(&self, unit: &str) -> PathBuf {
        Path::new(&self.prefix)
            .join("lib/systemd/system")
            .join(unit)
    }

    fn every_installed_path(&self) -> Vec<PathBuf> {
        once(PathBuf::from(self.binary_path()))
            .chain(unit_files(self).map(|file| file.destination))
            .chain(once(openrc_script(self).destination))
            .chain(
                INITRD_GENERATORS
                    .into_iter()
                    .flat_map(initrd_hook_files)
                    .map(|file| file.destination),
            )
            .collect()
    }
}

impl InitrdGenerator {
    fn install_hint(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Dracut => Some("rebuild the initramfs: sudo dracut --force"),
            Self::Mkinitcpio => Some(
                "add sd-bootvine after systemd in HOOKS in /etc/mkinitcpio.conf, then run: sudo \
                 mkinitcpio -P",
            ),
        }
    }

    fn removal_hint(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Dracut => Some("rebuild the initramfs without bootvine: sudo dracut --force"),
            Self::Mkinitcpio => Some(
                "remove sd-bootvine from HOOKS in /etc/mkinitcpio.conf, then run: sudo mkinitcpio \
                 -P",
            ),
        }
    }
}

fn running_binary() -> Result<PathBuf, InstallError> {
    env::current_exe().map_err(|source| InstallError::File {
        path: PathBuf::from("/proc/self/exe"),
        source,
    })
}

fn binary_file(target: &InstallTarget) -> Result<Option<InstalledFile>, InstallError> {
    let running = running_binary()?;
    let destination = PathBuf::from(target.binary_path());
    let staged_destination = target.staged(&destination);
    match fs::canonicalize(&staged_destination) {
        Ok(resolved) if resolved == running => return Ok(None),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            return Err(InstallError::File {
                path: staged_destination,
                source: error,
            });
        }
    }
    let contents = fs::read(&running).map_err(|source| InstallError::File {
        path: running,
        source,
    })?;
    Ok(Some(InstalledFile {
        destination,
        contents,
        mode: 0o755,
    }))
}

fn unit_files(target: &InstallTarget) -> impl Iterator<Item = InstalledFile> {
    let binary_path = target.binary_path();
    PACKAGED_UNITS
        .iter()
        .chain(once(&RESUME_DROP_IN))
        .map(move |unit| InstalledFile {
            destination: target.unit_path(unit.name),
            contents: unit
                .contents
                .replace(PACKAGED_BINARY_PATH, &binary_path)
                .into_bytes(),
            mode: 0o644,
        })
}

fn openrc_script(target: &InstallTarget) -> InstalledFile {
    InstalledFile {
        destination: PathBuf::from(OPENRC_SCRIPT.name),
        contents: OPENRC_SCRIPT
            .contents
            .replace(PACKAGED_BINARY_PATH, &target.binary_path())
            .into_bytes(),
        mode: 0o755,
    }
}

fn service_files(target: &InstallTarget) -> Vec<InstalledFile> {
    match target.installed_manager() {
        InstalledManager::Systemd => unit_files(target).collect(),
        InstalledManager::Openrc => vec![openrc_script(target)],
    }
}

pub(super) fn initrd_hook_files(initrd: InitrdGenerator) -> Vec<InstalledFile> {
    match initrd {
        InitrdGenerator::None => Vec::new(),
        InitrdGenerator::Dracut => vec![
            InstalledFile {
                destination: Path::new(DRACUT_MODULE_DIR).join("module-setup.sh"),
                contents: DRACUT_MODULE_SETUP.as_bytes().to_vec(),
                mode: 0o755,
            },
            InstalledFile {
                destination: PathBuf::from(DRACUT_CONF),
                contents: b"add_dracutmodules+=\" bootvine \"\n".to_vec(),
                mode: 0o644,
            },
        ],
        InitrdGenerator::Mkinitcpio => vec![InstalledFile {
            destination: PathBuf::from(MKINITCPIO_HOOK),
            contents: MKINITCPIO_INSTALL_HOOK.as_bytes().to_vec(),
            mode: 0o644,
        }],
    }
}

fn sibling_for_replacement(path: &Path) -> PathBuf {
    let mut file_name = OsString::from(".");
    file_name.push(path.file_name().unwrap_or_default());
    file_name.push(".bootvine-new");
    path.with_file_name(file_name)
}

fn write_installed_file(target: &InstallTarget, file: &InstalledFile) -> Result<(), InstallError> {
    let path = target.staged(&file.destination);
    let replacement = sibling_for_replacement(&path);
    replace_file(&path, &replacement, file).map_err(|source| InstallError::File { path, source })
}

fn replace_file(path: &Path, replacement: &Path, file: &InstalledFile) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(replacement, &file.contents)?;
    fs::set_permissions(replacement, Permissions::from_mode(file.mode))?;
    fs::rename(replacement, path)
}

fn remove_if_present(path: PathBuf) -> Result<(), InstallError> {
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(source) => Err(InstallError::File { path, source }),
    }
}

pub(super) fn run_program(
    program: InstallProgram,
    configure: impl FnOnce(&mut Command) -> &mut Command,
) -> Result<(), InstallError> {
    let status = configure(&mut Command::new(program.executable()))
        .status()
        .map_err(|source| InstallError::Spawn { program, source })?;
    if status.success() {
        Ok(())
    } else {
        Err(InstallError::Failed { program, status })
    }
}

fn systemctl<'a>(arguments: impl IntoIterator<Item = &'a str>) -> Result<(), InstallError> {
    run_program(InstallProgram::Systemctl, |command| command.args(arguments))
}

fn rc_update<'a>(arguments: impl IntoIterator<Item = &'a str>) -> Result<(), InstallError> {
    run_program(InstallProgram::RcUpdate, |command| command.args(arguments))
}

fn unit_names() -> impl Iterator<Item = &'static str> {
    PACKAGED_UNITS.iter().map(|unit| unit.name)
}

fn rerun_with_sudo() -> Result<(), InstallError> {
    let binary = running_binary()?;
    run_program(InstallProgram::Sudo, |command| {
        command.arg(binary).args(env::args_os().skip(1))
    })
}

pub fn install_files(options: &InstallOptions) -> Result<(), InstallError> {
    let target = &options.target;
    let installed_manager = target.installed_manager();
    if installed_manager == InstalledManager::Openrc && options.initrd != InitrdGenerator::None {
        return Err(InstallError::InitrdNeedsSystemd);
    }
    if target.privilege() == InstallPrivilege::NeedsSudo {
        return rerun_with_sudo();
    }
    binary_file(target)?
        .into_iter()
        .chain(service_files(target))
        .chain(initrd_hook_files(options.initrd))
        .try_for_each(|file| write_installed_file(target, &file))?;
    if target.root() != InstallRoot::LiveSystem {
        return Ok(());
    }
    match installed_manager {
        InstalledManager::Systemd => {
            systemctl(["daemon-reload"])?;
            match options.activation {
                UnitActivation::Enable => systemctl(once("enable").chain(unit_names()))?,
                UnitActivation::LeaveDisabled => {}
            }
        }
        InstalledManager::Openrc if options.activation == UnitActivation::Enable => {
            rc_update(["add", OPENRC_SERVICE, OPENRC_RUNLEVEL])?;
        }
        InstalledManager::Openrc => {}
    }
    if let Some(hint) = options.initrd.install_hint() {
        println!("{hint}");
    }
    Ok(())
}

fn installed_initrd_hooks(target: &InstallTarget) -> Vec<InitrdGenerator> {
    INITRD_GENERATORS
        .into_iter()
        .filter(|generator| {
            initrd_hook_files(*generator)
                .iter()
                .any(|file| target.staged(&file.destination).exists())
        })
        .collect()
}

pub fn uninstall_files(options: &UninstallOptions) -> Result<(), InstallError> {
    let target = &options.target;
    if target.privilege() == InstallPrivilege::NeedsSudo {
        return rerun_with_sudo();
    }
    let removed_initrd_hooks = installed_initrd_hooks(target);
    if target.root() == InstallRoot::LiveSystem {
        let installed_units: Vec<&str> = unit_names()
            .filter(|unit| target.unit_path(unit).exists())
            .collect();
        if !installed_units.is_empty() {
            systemctl(once("disable").chain(installed_units))?;
        }
        if Path::new("/etc/runlevels")
            .join(OPENRC_RUNLEVEL)
            .join(OPENRC_SERVICE)
            .exists()
        {
            rc_update(["del", OPENRC_SERVICE, OPENRC_RUNLEVEL])?;
        }
    }
    target
        .every_installed_path()
        .into_iter()
        .try_for_each(|path| remove_if_present(target.staged(&path)))?;
    let resume_drop_in_dir = target.staged(&target.unit_path(RESUME_DROP_IN_DIR));
    match fs::remove_dir(&resume_drop_in_dir) {
        Ok(()) => {}
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty
            ) => {}
        Err(error) => {
            return Err(InstallError::File {
                path: resume_drop_in_dir,
                source: error,
            });
        }
    }
    let dracut_module_dir = target.staged(Path::new(DRACUT_MODULE_DIR));
    match fs::remove_dir(&dracut_module_dir) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            return Err(InstallError::File {
                path: dracut_module_dir,
                source: error,
            });
        }
    }
    if target.root() == InstallRoot::LiveSystem {
        if target.installed_manager() == InstalledManager::Systemd {
            systemctl(["daemon-reload"])?;
        }
        removed_initrd_hooks
            .into_iter()
            .filter_map(InitrdGenerator::removal_hint)
            .for_each(|hint| println!("{hint}"));
    }
    Ok(())
}
