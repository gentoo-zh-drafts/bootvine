BOOT_COUNT = 3


def unit_state(unit):
    return machine.succeed(f"systemctl is-active {unit} || true").strip()


def greeter_running():
    return machine.execute("pgrep -u plasmalogin -f plasma-login-greeter")[0] == 0


def check_greeter_survives(boot_number):
    retry(lambda _: greeter_running(), timeout_seconds=300)
    retry(lambda _: unit_state("bootvine") == "inactive", timeout_seconds=120)
    machine.sleep(5)
    handover_journal = machine.succeed(
        "journalctl -b -o short-monotonic -u bootvine -u plasmalogin "
        "| grep -E 'reached|took the console|switching back|Jumping to VT|exited with'"
    )
    print(f"boot {boot_number}:\n{handover_journal}")
    terminal_in_front = foreground_terminal()
    machine.screenshot(f"plasma-login-boot-{boot_number}")
    assert "exited with 64" not in handover_journal, f"boot {boot_number}: the greeter helper lost its terminal"
    assert "switching back" not in handover_journal, f"boot {boot_number}: bootvine reclaimed the console from the greeter"
    assert greeter_running(), f"boot {boot_number}: the greeter is no longer running"
    assert terminal_in_front != f"tty{BOOTVINE_TERMINAL}", f"boot {boot_number}: bootvine is still in front of the greeter"


for boot_number in range(1, BOOT_COUNT + 1):
    machine.start()
    check_greeter_survives(boot_number)
    machine.shutdown()
