machine.start()
wait_for_held_boot()
run_systemctl("isolate --no-block rescue.target")
wait_for_unit_state("rescue.service", "active", timeout_seconds=60)
retry(lambda _: maintenance_shell_shown("rescue"), timeout_seconds=30)
print(foreground_console_text())
print(bootvine_journal())
assert unit_state("bootvine") != "active", "bootvine still runs in rescue mode"
wait_for_show_status("yes")
assert console_level() != "1", "the kernel level was not restored"
