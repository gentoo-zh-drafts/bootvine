def emergency_message_shown(last_try):
    shown = foreground_console_text()
    if last_try:
        print(shown)
        print(bootvine_journal())
    return "emergency mode" in shown or "root account is locked" in shown


machine.start()
wait_for_held_boot()
machine.succeed("systemctl start --no-block essential-mount-check")
retry(lambda _: unit_state("emergency.service") == "active", timeout_seconds=60)
retry(emergency_message_shown, timeout_seconds=30)
shown = foreground_console_text()
print(shown)
assert unit_state("bootvine") != "active", "bootvine still runs in emergency mode"
assert "essential-mount-check" in shown, "the failed unit is not in the summary"
assert "superblock is corrupt" in shown, "the summary misses the failed unit's journal line"
wait_for_show_status("yes")
assert console_level() != "1", "the kernel level was not restored"
assert_no_panic()
