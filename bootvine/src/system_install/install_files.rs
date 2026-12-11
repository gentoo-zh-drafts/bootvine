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

#[cfg(feature = "openrc")]
use bootvine_openrc_link::OpenrcLink;
use bootvine_screen::{
    init_system_install::{InitramfsGenerator, InitramfsSupport, PackagedFile},
    service_manager::ServiceManager,
};
#[cfg(feature = "systemd")]
use bootvine_systemd_link::SystemdLink;
use clap::{Args, ValueEnum};
use rustix::process::geteuid;

#[cfg(all(feature = "systemd", feature = "openrc"))]
use crate::console_session::service_manager::OPENRC_RUNLEVEL_FILE;
use crate::system_install::install_error::InstallError;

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
    #[cfg(feature = "systemd")]
    Systemd,
    #[cfg(feature = "openrc")]
    Openrc,
}

pub(super) enum InstalledManager {
    #[cfg(feature = "systemd")]
    Systemd(SystemdLink),
    #[cfg(feature = "openrc")]
    Openrc(OpenrcLink),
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
    #[cfg(all(feature = "systemd", feature = "openrc"))]
    if Path::new(OPENRC_RUNLEVEL_FILE).is_file() {
        return InstalledManager::Openrc(OpenrcLink::default());
    }
    #[cfg(feature = "systemd")]
    {
        InstalledManager::Systemd(SystemdLink)
    }
    #[cfg(not(feature = "systemd"))]
    {
        InstalledManager::Openrc(OpenrcLink::default())
    }
}

struct InstalledFile {
    destination: PathBuf,
    contents: Vec<u8>,
    mode: u32,
}

impl From<PackagedFile> for InstalledFile {
    fn from(packaged_file: PackagedFile) -> Self {
        Self {
            destination: packaged_file.destination,
            contents: packaged_file.contents.into_bytes(),
            mode: packaged_file.mode,
        }
    }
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
            #[cfg(feature = "openrc")]
            ManagerChoice::Openrc => InstalledManager::Openrc(OpenrcLink::default()),
            #[cfg(feature = "systemd")]
            ManagerChoice::Systemd => InstalledManager::Systemd(SystemdLink),
            ManagerChoice::Detect => running_manager(),
        }
    }

    fn binary_path(&self) -> String {
        format!("{}/bin/bootvine", self.prefix.trim_end_matches('/'))
    }

    fn every_installed_path(&self, service_manager: &impl ServiceManager) -> Vec<PathBuf> {
        once(PathBuf::from(self.binary_path()))
            .chain(
                service_manager
                    .packaged_files(Path::new(&self.prefix), &self.binary_path())
                    .into_iter()
                    .chain(
                        InitramfsGenerator::ALL
                            .into_iter()
                            .flat_map(|generator| service_manager.initramfs_hook_files(generator)),
                    )
                    .map(|file| file.destination),
            )
            .collect()
    }
}

impl From<InitrdGenerator> for Vec<InitramfsGenerator> {
    fn from(initrd: InitrdGenerator) -> Self {
        match initrd {
            InitrdGenerator::None => Vec::new(),
            InitrdGenerator::Dracut => vec![InitramfsGenerator::Dracut],
            InitrdGenerator::Mkinitcpio => vec![InitramfsGenerator::Mkinitcpio],
        }
    }
}

fn install_hint(generator: InitramfsGenerator) -> &'static str {
    match generator {
        InitramfsGenerator::Dracut => "rebuild the initramfs: sudo dracut --force",
        InitramfsGenerator::Mkinitcpio => {
            "add sd-bootvine after systemd in HOOKS in /etc/mkinitcpio.conf, then run: sudo \
             mkinitcpio -P"
        }
    }
}

fn removal_hint(generator: InitramfsGenerator) -> &'static str {
    match generator {
        InitramfsGenerator::Dracut => "rebuild the initramfs without bootvine: sudo dracut --force",
        InitramfsGenerator::Mkinitcpio => {
            "remove sd-bootvine from HOOKS in /etc/mkinitcpio.conf, then run: sudo mkinitcpio -P"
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

fn remove_directory_if_empty(path: PathBuf) -> Result<(), InstallError> {
    match fs::remove_dir(&path) {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty
            ) =>
        {
            Ok(())
        }
        Err(source) => Err(InstallError::File { path, source }),
    }
}

fn rerun_with_sudo() -> Result<(), InstallError> {
    let binary = running_binary()?;
    let status = Command::new("sudo")
        .arg(binary)
        .args(env::args_os().skip(1))
        .status()
        .map_err(InstallError::SudoSpawn)?;
    if status.success() {
        Ok(())
    } else {
        Err(InstallError::SudoFailed(status))
    }
}

pub fn install_files(options: &InstallOptions) -> Result<(), InstallError> {
    match options.target.installed_manager() {
        #[cfg(feature = "systemd")]
        InstalledManager::Systemd(service_manager) => install_with(&service_manager, options),
        #[cfg(feature = "openrc")]
        InstalledManager::Openrc(service_manager) => install_with(&service_manager, options),
    }
}

fn install_with<Manager: ServiceManager>(
    service_manager: &Manager,
    options: &InstallOptions,
) -> Result<(), InstallError>
where
    InstallError: From<Manager::InstallError>,
{
    let target = &options.target;
    let hook_generators = Vec::<InitramfsGenerator>::from(options.initrd);
    if !hook_generators.is_empty()
        && service_manager.initramfs_support() == InitramfsSupport::Unsupported
    {
        return Err(InstallError::InitramfsUnsupported);
    }
    if target.privilege() == InstallPrivilege::NeedsSudo {
        return rerun_with_sudo();
    }
    let packaged_files = service_manager
        .packaged_files(Path::new(&target.prefix), &target.binary_path())
        .into_iter()
        .chain(
            hook_generators
                .iter()
                .flat_map(|generator| service_manager.initramfs_hook_files(*generator)),
        )
        .map(InstalledFile::from);
    binary_file(target)?
        .into_iter()
        .chain(packaged_files)
        .try_for_each(|file| write_installed_file(target, &file))?;
    if target.root() != InstallRoot::LiveSystem {
        return Ok(());
    }
    service_manager.reload_units()?;
    match options.activation {
        UnitActivation::Enable => service_manager.activate()?,
        UnitActivation::LeaveDisabled => {}
    }
    hook_generators
        .into_iter()
        .for_each(|generator| println!("{}", install_hint(generator)));
    Ok(())
}

pub fn uninstall_files(options: &UninstallOptions) -> Result<(), InstallError> {
    match options.target.installed_manager() {
        #[cfg(feature = "systemd")]
        InstalledManager::Systemd(service_manager) => uninstall_with(&service_manager, options),
        #[cfg(feature = "openrc")]
        InstalledManager::Openrc(service_manager) => uninstall_with(&service_manager, options),
    }
}

fn uninstall_with<Manager: ServiceManager>(
    service_manager: &Manager,
    options: &UninstallOptions,
) -> Result<(), InstallError>
where
    InstallError: From<Manager::InstallError>,
{
    let target = &options.target;
    if target.privilege() == InstallPrivilege::NeedsSudo {
        return rerun_with_sudo();
    }
    let removed_hooks: Vec<InitramfsGenerator> = InitramfsGenerator::ALL
        .into_iter()
        .filter(|generator| {
            service_manager
                .initramfs_hook_files(*generator)
                .iter()
                .any(|file| target.staged(&file.destination).exists())
        })
        .collect();
    if target.root() == InstallRoot::LiveSystem {
        service_manager.deactivate(Path::new(&target.prefix))?;
    }
    target
        .every_installed_path(service_manager)
        .into_iter()
        .try_for_each(|path| remove_if_present(target.staged(&path)))?;
    service_manager
        .packaged_directories(Path::new(&target.prefix))
        .into_iter()
        .try_for_each(|directory| remove_directory_if_empty(target.staged(&directory)))?;
    if target.root() == InstallRoot::LiveSystem {
        service_manager.reload_units()?;
        removed_hooks
            .into_iter()
            .for_each(|generator| println!("{}", removal_hint(generator)));
    }
    Ok(())
}
