def unit_state(unit):
    return machine.succeed(f"systemctl is-active {unit} || true").strip()


machine.start()
retry(lambda _: unit_state("greeter-gate") == "activating", timeout_seconds=120)
retry(lambda _: foreground_terminal() == f"tty{BOOTVINE_TERMINAL}", timeout_seconds=60)
assert unit_state("bootvine") == "active", "bootvine is not watching the boot"

machine.succeed("systemctl kill --signal=SIGSTOP bootvine")
machine.succeed("touch /run/release-greeter")
retry(lambda _: unit_state("sample-greeter") == "active", timeout_seconds=60)
retry(lambda _: foreground_terminal() == "tty1", timeout_seconds=30)
machine.sleep(1)
machine.succeed(
    "systemd-run --unit=foreground-sampler --setenv=PATH=/run/current-system/sw/bin /bin/sh -c "
    "'for step in $(seq 150); do cat /sys/class/tty/tty0/active; sleep 0.1; done > /run/foreground-samples'"
)
machine.succeed("systemctl kill --signal=SIGCONT bootvine")

retry(
    lambda _: len(machine.succeed("cat /run/foreground-samples || true").split()) == 150,
    timeout_seconds=60,
)
retry(lambda _: unit_state("bootvine") == "inactive", timeout_seconds=60)
foreground_samples = machine.succeed("cat /run/foreground-samples").split()
assert foreground_samples, "the foreground sampler recorded nothing"
journal = bootvine_journal()
print(journal)
print(f"foreground terminals sampled after resuming bootvine: {sorted(set(foreground_samples))}")
terminal_in_front = foreground_terminal()
print(f"foreground terminal after bootvine exited: {terminal_in_front}")
assert f"tty{BOOTVINE_TERMINAL}" not in foreground_samples, "bootvine switched back to its terminal after the greeter took tty1"
assert "switching back" not in journal, "bootvine waited for a hand-over that had already happened"
assert terminal_in_front == "tty1", f"the greeter lost its terminal, {terminal_in_front} is in front"
