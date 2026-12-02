def unit_state(unit):
    return machine.execute(f"systemctl is-active {unit}")[1].strip()


def main_process_name(unit):
    status, name = machine.execute(
        f"cat /proc/$(systemctl show --property MainPID --value {unit})/comm"
    )
    return name.strip() if status == 0 else ""


def viewer_pid():
    return machine.succeed("systemctl show bootvine --property=MainPID --value").strip()


def manager_show_status():
    return machine.succeed("systemctl show --property=ShowStatus --value").strip()


def console_level():
    return machine.succeed("cut -f1 /proc/sys/kernel/printk").strip()


def wait_for_unit_state(unit, expected, timeout_seconds=30):
    retry(lambda _: unit_state(unit) == expected, timeout_seconds=timeout_seconds)


def wait_for_show_status(expected):
    retry(lambda _: manager_show_status() == expected, timeout_seconds=30)


def wait_for_viewer_state(expected):
    wait_for_unit_state("bootvine", expected)


def run_systemctl(*commands):
    machine.succeed(*(f"systemctl --no-ask-password {command}" for command in commands))


def release_unit(unit):
    machine.succeed(f"touch /run/release-{unit}")
