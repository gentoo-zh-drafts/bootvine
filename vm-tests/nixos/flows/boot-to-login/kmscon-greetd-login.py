HANDOVER_LIMIT_SECONDS = 5


def journal_seconds(message):
    stamped = machine.succeed(f"journalctl -b -o short-unix {BOOTVINE_ENTRIES} --grep '{message}'")
    return float(stamped.split()[0])


machine.start()
retry(lambda _: main_process_name("bootvine") == "kmscon", timeout_seconds=60)
assert_no_status_output_on("tty1")
assert_terminal_font_probed("JetBrainsMono Nerd Font Mono")
release_unit("initrd-hardware-probe")
machine.switch_root()

machine.wait_for_unit("greetd.service")
machine.wait_until_tty_matches("1", "Username:")
greeter_shown_at = float(machine.succeed("date +%s.%N"))
machine.wait_for_unit("graphical.target")
wait_for_unit_state("bootvine", "inactive", timeout_seconds=60)
bootvine_gone_at = float(machine.succeed("date +%s.%N"))

journal = bootvine_journal()
print(journal)
print(f"bootvine left {bootvine_gone_at - greeter_shown_at:.1f} s after the greeter was drawn")
handed_over_at = journal_seconds("handing the console over")
kmscon_launch = machine.succeed("systemctl show --property=ExecStart --value bootvine-shutdown")
kmscon_config_directory = kmscon_launch.split("--configdir=")[1].split()[0].strip('"')
kmscon_config = machine.succeed(f"cat {kmscon_config_directory}/kmscon.conf")
assert "palette=custom" in kmscon_config, kmscon_config
assert "palette-light-red=255, 0, 0" in kmscon_config, kmscon_config
assert "nothing took the console" not in journal, "bootvine waited in vain for the display manager"
assert bootvine_gone_at - handed_over_at < HANDOVER_LIMIT_SECONDS, "the hand-over took too long"
assert foreground_terminal() == "tty1", f"the greeter is not in front: {foreground_terminal()}"

start_session_holding_its_terminal()
machine.succeed("systemctl poweroff --no-block")
wait_for_unit_state("sample-database", "deactivating", timeout_seconds=60)
retry(lambda _: main_process_name("bootvine-shutdown") == "kmscon", timeout_seconds=60)
assert_shutdown_took_the_terminal_from_the_session()
retry(
    lambda _: "watching the boot" in machine.succeed("journalctl -b -o cat -u bootvine-shutdown"),
    timeout_seconds=30,
)
machine.wait_for_text("sample-database")
machine.screenshot("kmscon-contest-terminal-shutdown")
release_unit("sample-database")
machine.wait_for_shutdown()
