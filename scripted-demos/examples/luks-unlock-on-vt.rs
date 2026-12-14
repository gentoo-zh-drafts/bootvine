use bootvine_service_manager::console_session_error::ConsoleSessionError;
use scripted_demos::{
    scenarios::luks_unlock,
    scripted_boot::{DemoConsole, play},
};

fn main() -> Result<(), ConsoleSessionError> {
    ratatui::run(|terminal| {
        play(
            terminal,
            &luks_unlock::SCENARIO,
            DemoConsole::VirtualTerminal,
        )
    })
}
