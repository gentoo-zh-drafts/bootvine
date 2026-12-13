def assert_console_handed_to_shell(mode):
    retry(lambda _: maintenance_shell_shown(mode), timeout_seconds=30)
    shown = foreground_console_text()
    print(shown)
    print(bootvine_journal())
    assert unit_state("bootvine") != "active", f"bootvine still runs in {mode} mode"
    wait_for_show_status("yes")
    assert console_level() != "1", "the kernel level was not restored"
    return shown


with subtest("isolating the rescue target hands the console to the rescue shell"):
    machine.start()
    wait_for_held_boot()
    run_systemctl("isolate --no-block rescue.target")
    wait_for_unit_state("rescue.service", "active", timeout_seconds=60)
    assert_console_handed_to_shell("rescue")
    machine.shutdown()

with subtest("a failed essential unit is summarised above the emergency shell"):
    machine.start()
    wait_for_held_boot()
    machine.succeed("systemctl start --no-block essential-mount-check")
    wait_for_unit_state("emergency.service", "active", timeout_seconds=60)
    shown = assert_console_handed_to_shell("emergency")
    assert "essential-mount-check" in shown, "the failed unit is not in the summary"
    assert "superblock is corrupt" in shown, "the summary misses the failed unit's journal line"
