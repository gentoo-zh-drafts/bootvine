def unit_state(unit):
    return machine.execute(f"systemctl is-active {unit}")[1].strip()


def show_status():
    return machine.succeed("systemctl show --property=ShowStatus --value").strip()


def console_level():
    return machine.succeed("cut -f1 /proc/sys/kernel/printk").strip()


def viewer_pid():
    return machine.succeed("systemctl show bootvine --property=MainPID --value").strip()


def wait_for_show_status(expected):
    retry(lambda _: show_status() == expected, timeout_seconds=30)


def wait_for_viewer_state(expected):
    retry(lambda _: unit_state("bootvine") == expected, timeout_seconds=30)


def wait_for_held_boot():
    wait_for_screen("Stage 2", "Boot held for the check")
    assert_bootvine_in_front()
    wait_for_show_status("no")


def release_boot():
    machine.succeed("touch /run/release-boot-hold")
    wait_for_viewer_state("inactive")
    machine.wait_until_tty_matches("1", "login: ")


def assert_no_panic():
    journal = bootvine_journal()
    print(journal)
    assert "panicked" not in journal, "bootvine panicked"
