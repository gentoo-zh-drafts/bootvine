SESSION_TERMINAL = "tty2"


def start_session_holding_its_terminal():
    machine.succeed("systemctl start session-terminal-holder")
    retry(lambda _: foreground_terminal() == SESSION_TERMINAL, timeout_seconds=30)


def assert_shutdown_took_the_terminal_from_the_session():
    reached_front = bootvine_reaches_front(timeout_seconds=15)
    holder_journal = machine.succeed("journalctl -b -o cat -u session-terminal-holder")
    print(holder_journal)
    print(machine.succeed("journalctl -b -o cat -u bootvine-shutdown"))
    terminal_in_front = foreground_terminal()
    assert "release requested" in holder_journal, "bootvine never asked the session terminal to release"
    assert "releasing the terminal failed" in holder_journal, "the session teardown did not lose the switch"
    assert reached_front, f"bootvine-shutdown drew its screen but {terminal_in_front} stayed in front"
