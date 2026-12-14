use bootvine_service_manager::console_session_error::ConsoleSessionError;
use scripted_demos::{
    scenarios::boot,
    scripted_boot::{DemoConsole, play},
};

fn main() -> Result<(), ConsoleSessionError> {
    ratatui::run(|terminal| play(terminal, &boot::SCENARIO, DemoConsole::VirtualTerminal))
}
