use std::{
    fmt::Display,
    io::ErrorKind,
    panic,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

use bootvine_screen::{
    boot_model::{BootProgress, RootRequest, RunRequest, Scope},
    screen_settings::{
        base16_scheme::SchemeSource,
        config_file::{ConfigFile, Timing, default_config_table},
    },
};
use bootvine_service_manager::{STARTING_MESSAGE, service_manager::ServiceManager};
use clap::{Args, Parser, Subcommand, ValueEnum};
use jiff::fmt::friendly::SpanParser;
use ser_nix::Error as NixError;
use toml::ser::Error as TomlError;
use tracing::{error, info};
use tracing_subscriber::{filter::LevelFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[cfg(feature = "fontconfig")]
use crate::system_install::initrd_font_files::{CopyFontFilesOptions, copy_font_files};
use crate::{
    config_reading::{ConfigError, read_config_file, read_config_with_theme, read_theme_scheme},
    console_session::{
        live_runtime::hosted_console_look,
        resume_console::{close_resume_console, open_resume_console},
        saved_console_state::{
            StatusOutputRestore, console_runtime, restore_console_state, save_console_state,
            take_shutdown_console,
        },
        terminal_font_coverage::TerminalFontError,
        watch_loop::{Settings, run},
    },
    system_install::{
        install_files::{InstallOptions, UninstallOptions, install_files, uninstall_files},
        install_health::{OverallHealth, report_health},
    },
};

#[derive(Parser)]
#[command(
    version,
    about = "Live dependency tree of boot jobs under systemd or OpenRC",
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    watch: WatchOptions,
}

#[derive(Clone, Copy, ValueEnum)]
enum WatchedScope {
    System,
    User,
}

#[derive(Clone, Copy, ValueEnum)]
enum WatchedRun {
    Boot,
    Shutdown,
}

#[derive(Args)]
struct WatchOptions {
    #[arg(
        long = "user",
        num_args = 0,
        default_value = "system",
        default_missing_value = "user",
        help = "Watch the user service manager instead of PID 1"
    )]
    scope: WatchedScope,
    #[arg(
        long = "shutdown",
        num_args = 0,
        default_value = "boot",
        default_missing_value = "shutdown",
        help = "Follow a shutdown instead of a boot; started by bootvine-shutdown.service"
    )]
    request: WatchedRun,
    #[arg(
        long,
        help = "Root unit of the tree; defaults to the manager's default target"
    )]
    target: Option<String>,
    #[arg(
        long,
        value_parser = |raw: &str| SpanParser::new().parse_unsigned_duration(raw),
        help = "How long the final frame stays on screen, e.g. 1s or 500ms; overrides \
                timing.keep-final-frame-for"
    )]
    hold: Option<Duration>,
    #[arg(
        long,
        default_value = "/etc/bootvine.toml",
        help = "TOML file with [colors], [palette], [console-palette], [theme] and [timing] \
                tables; see `bootvine defaults`"
    )]
    config: PathBuf,
}

#[derive(Args)]
struct ThemeFileOptions {
    #[arg(
        long,
        default_value = "/etc/bootvine.toml",
        help = "Config file that names the theme"
    )]
    config: PathBuf,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Print every setting with its default value")]
    Defaults(DefaultsOptions),
    #[command(
        about = "Exit with an error if a config file, or the theme it names, is unreadable or \
                 invalid"
    )]
    Check(CheckOptions),
    #[command(
        about = "Print the base16 scheme file the config names, for an initramfs hook to copy; \
                 prints nothing for the built-in theme"
    )]
    ThemeFile(ThemeFileOptions),
    #[command(
        about = "Install this binary and the systemd units or OpenRC script, and enable them; \
                 asks sudo when needed"
    )]
    Install(InstallOptions),
    #[command(about = "Disable and remove what install put in place")]
    Uninstall(UninstallOptions),
    #[command(
        about = "Check that the units, the config, the initramfs and this boot's run of bootvine \
                 are in order, with a fix for each problem"
    )]
    Health,
    #[command(
        about = "Let the kernel's image loading progress reach the console; started before \
                 systemd-hibernate-resume.service"
    )]
    OpenResumeConsole,
    #[command(
        about = "Exit 0 while the boot is in progress and 1 once it has finished; run as \
                 ExecCondition of bootvine.service"
    )]
    BootInProgress,
    #[command(about = "Undo open-resume-console when no hibernated image was restored")]
    CloseResumeConsole,
    #[command(
        about = "Remember the kernel console level before the viewer silences it; run as \
                 ExecStartPre of the bootvine units"
    )]
    SaveConsoleState,
    #[command(
        about = "Save the console state, bring bootvine's terminal forward and silence the status \
                 output of the service manager before the viewer starts; run as ExecStartPre of \
                 bootvine-shutdown.service"
    )]
    TakeShutdownConsole,
    #[command(
        about = "Restore the kernel console level and systemd's status output however the viewer \
                 ended; run as ExecStopPost of the bootvine units"
    )]
    RestoreConsoleState(RestoreConsoleOptions),
    #[cfg(feature = "fontconfig")]
    #[command(
        about = "Copy the regular and bold files of a font family into a directory, for an \
                 initramfs that runs bootvine inside kmscon; warns when the font lacks Nerd Font \
                 glyphs"
    )]
    CopyFontFiles(CopyFontFilesOptions),
}

#[derive(Args)]
struct RestoreConsoleOptions {
    #[arg(
        long,
        value_enum,
        default_value_t = StatusOutputRestore::Always,
        help = "When to restore systemd's status output: always, or unless the unit exited \
                cleanly (SERVICE_RESULT=success), which leaves it silenced for \
                bootvine-shutdown.service to restore"
    )]
    status_output: StatusOutputRestore,
}

#[derive(Args)]
struct DefaultsOptions {
    #[arg(long, value_enum, default_value_t = DefaultsFormat::Toml)]
    format: DefaultsFormat,
}

#[derive(Args)]
struct CheckOptions {
    #[arg(help = "Config file to check, such as /etc/bootvine.toml")]
    path: PathBuf,
}

#[derive(Clone, Copy, ValueEnum)]
enum DefaultsFormat {
    Toml,
    Nix,
}

pub fn run_command_line<Manager: ServiceManager + Default>() -> ExitCode {
    let service_manager = Manager::default();
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Defaults(options)) => report_outcome(
            render_defaults(options.format).map(|text| println!("{}", text.trim_end())),
        ),
        Some(Command::Check(options)) => report_outcome(
            read_config_with_theme(&options.path)
                .map(drop)
                .map_err(|source| ConfigFileError {
                    path: options.path,
                    source,
                }),
        ),
        Some(Command::ThemeFile(options)) => report_outcome(print_theme_file(&options.config)),
        Some(Command::Install(options)) => {
            report_outcome(install_files(&service_manager, &options))
        }
        Some(Command::Uninstall(options)) => {
            report_outcome(uninstall_files(&service_manager, &options))
        }
        Some(Command::Health) => match report_health(&service_manager) {
            Ok(OverallHealth::Healthy) => ExitCode::SUCCESS,
            Ok(OverallHealth::Unhealthy) => ExitCode::FAILURE,
            Err(error) => report_outcome(Err(error)),
        },
        Some(Command::BootInProgress) => match current_boot_progress(&service_manager) {
            Ok(BootProgress::InProgress) => ExitCode::SUCCESS,
            Ok(BootProgress::Finished) => ExitCode::FAILURE,
            Err(error) => {
                eprintln!("bootvine: {error}");
                ExitCode::from(255)
            }
        },
        Some(Command::OpenResumeConsole) => report_outcome(open_resume_console()),
        Some(Command::CloseResumeConsole) => report_outcome(close_resume_console()),
        Some(Command::SaveConsoleState) => report_outcome(save_console_state()),
        Some(Command::TakeShutdownConsole) => {
            report_outcome(take_shutdown_console(&service_manager))
        }
        Some(Command::RestoreConsoleState(options)) => report_outcome(restore_console_state(
            &service_manager,
            options.status_output,
        )),
        #[cfg(feature = "fontconfig")]
        Some(Command::CopyFontFiles(options)) => report_outcome(copy_font_files(&options)),
        None => watch_boot(service_manager, cli.watch),
    }
}

fn current_boot_progress<Manager: ServiceManager>(
    service_manager: &Manager,
) -> Result<BootProgress, Manager::ManagerError> {
    console_runtime()?.block_on(service_manager.boot_progress())
}

fn report_outcome(outcome: Result<(), impl Display>) -> ExitCode {
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bootvine: {error}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", path.display())]
struct ConfigFileError {
    path: PathBuf,
    source: ConfigError,
}

#[derive(Debug, thiserror::Error)]
enum DefaultsError {
    #[error(transparent)]
    Toml(#[from] TomlError),
    #[error(transparent)]
    Nix(#[from] NixError),
}

fn print_theme_file(config_path: &Path) -> Result<(), ConfigFileError> {
    let config_file = match read_config_file(config_path) {
        Err(ConfigError::Unreadable(error)) if error.kind() == ErrorKind::NotFound => return Ok(()),
        read => read.map_err(|source| ConfigFileError {
            path: config_path.to_owned(),
            source,
        })?,
    };
    match config_file.theme.scheme_source() {
        SchemeSource::SchemeFile(scheme_path) => println!("{}", scheme_path.display()),
        SchemeSource::BuiltinScheme => {}
    }
    Ok(())
}

fn render_defaults(format: DefaultsFormat) -> Result<String, DefaultsError> {
    let defaults = default_config_table()?;
    Ok(match format {
        DefaultsFormat::Toml => toml::to_string_pretty(&defaults)?,
        DefaultsFormat::Nix => ser_nix::to_string(&defaults)?,
    })
}

fn watch_boot<Manager: ServiceManager>(
    service_manager: Manager,
    options: WatchOptions,
) -> ExitCode {
    match tracing_journald::layer() {
        Ok(journal_layer) => tracing_subscriber::registry()
            .with(journal_layer.with_field_prefix(None))
            .with(LevelFilter::INFO)
            .init(),
        Err(error) => eprintln!("bootvine: cannot log to the journal: {error}"),
    }
    let default_panic_hook = panic::take_hook();
    panic::set_hook(Box::new(move |panic_info| {
        error!(panic = %panic_info, "the viewer panicked");
        default_panic_hook(panic_info);
    }));
    info!(version = env!("CARGO_PKG_VERSION"), "{STARTING_MESSAGE}");
    match watch_settings(options) {
        Ok(settings) => report_outcome(run(service_manager, &settings)),
        Err(preparation_error) => report_outcome(Err::<(), _>(preparation_error)),
    }
}

#[derive(Debug, thiserror::Error)]
enum WatchPreparationError {
    #[error(transparent)]
    ConfigFile(#[from] ConfigFileError),
    #[error("terminal font: {0}")]
    TerminalFont(#[from] TerminalFontError),
}

fn watch_settings(options: WatchOptions) -> Result<Settings, WatchPreparationError> {
    let config_file_error = |source| ConfigFileError {
        path: options.config.clone(),
        source,
    };
    let config = match read_config_with_theme(&options.config) {
        Err(ConfigError::Unreadable(error)) if error.kind() == ErrorKind::NotFound => {
            let config_file = ConfigFile::default();
            let theme_scheme = read_theme_scheme(&config_file.theme)
                .map_err(|theme_error| config_file_error(ConfigError::from(theme_error)))?;
            config_file.into_config(theme_scheme)
        }
        read => read.map_err(config_file_error)?,
    };
    Ok(Settings {
        scope: match options.scope {
            WatchedScope::User => Scope::User,
            WatchedScope::System => Scope::System,
        },
        request: match options.request {
            WatchedRun::Shutdown => RunRequest::Shutdown,
            WatchedRun::Boot => RunRequest::Boot,
        },
        target: options
            .target
            .map_or(RootRequest::ManagerDefault, RootRequest::Named),
        timing: Timing {
            keep_final_frame_for: options.hold.unwrap_or(config.timing.keep_final_frame_for),
            ..config.timing
        },
        colors: config.colors,
        hosted_look: hosted_console_look()?,
    })
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::Cli;

    #[test]
    fn command_line_definition_passes_clap_checks() {
        Cli::command().debug_assert();
    }
}
