use bootvine_service_manager::console_session_error::ConsoleSessionError;
use scripted_demos::{
    scenarios::shutdown,
    scripted_boot::{DemoConsole, play},
};

fn main() -> Result<(), ConsoleSessionError> {
    ratatui::run(|terminal| play(terminal, &shutdown::SCENARIO, DemoConsole::VirtualTerminal))
}
