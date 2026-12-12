use std::process::ExitCode;

use bootvine::command_line::run_command_line;
#[cfg(feature = "openrc")]
use bootvine_openrc::OpenrcLink;
#[cfg(feature = "systemd")]
use bootvine_systemd::SystemdLink;

#[cfg(all(feature = "systemd", feature = "openrc"))]
compile_error!("enable only one of the features systemd and openrc");
#[cfg(not(any(feature = "systemd", feature = "openrc")))]
compile_error!("enable one of the features systemd and openrc");

#[cfg(feature = "systemd")]
type CompiledServiceManager = SystemdLink;
#[cfg(all(feature = "openrc", not(feature = "systemd")))]
type CompiledServiceManager = OpenrcLink;

fn main() -> ExitCode {
    run_command_line::<CompiledServiceManager>()
}
