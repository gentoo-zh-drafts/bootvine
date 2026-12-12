machine.start()
wait_for_unit_state("bootvine", "inactive", timeout_seconds=120)
machine.wait_until_tty_matches("1", "login: ")

machine.succeed("systemctl start session-terminal-holder")
retry(lambda _: foreground_terminal() == "tty2", timeout_seconds=30)

machine.succeed("systemctl poweroff --no-block")
wait_for_unit_state("sample-database", "deactivating", timeout_seconds=60)
retry(lambda _: main_process_name("bootvine-shutdown") == "kmscon", timeout_seconds=60)


reached_front = bootvine_reaches_front(timeout_seconds=15)

holder_journal = machine.succeed("journalctl -b -o cat -u session-terminal-holder")
print(holder_journal)
shutdown_journal = machine.succeed("journalctl -b -o cat -u bootvine-shutdown")
print(shutdown_journal)
terminal_in_front = foreground_terminal()
print(f"foreground terminal during shutdown: {terminal_in_front}")
assert "release requested" in holder_journal, "bootvine never asked the session terminal to release"
assert "releasing the terminal failed" in holder_journal, "the session teardown did not lose the switch"
assert reached_front, f"kmscon waited for its terminal while {terminal_in_front} stayed in front"
retry(
    lambda _: "watching the boot" in machine.succeed("journalctl -b -o cat -u bootvine-shutdown"),
    timeout_seconds=30,
)
machine.wait_for_text("sample-database")
machine.screenshot("kmscon-contest-terminal-shutdown")
release_unit("sample-database")
machine.wait_for_shutdown()
