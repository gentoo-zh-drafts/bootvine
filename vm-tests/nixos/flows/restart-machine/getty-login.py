def wait_for_finished_boot():
    machine.wait_for_unit("default.target")
    wait_for_viewer_state("inactive")
    machine.wait_until_tty_matches("1", "login: ")


def begin_shutdown(command):
    machine.succeed("rm -f /run/release-sample-database")
    machine.succeed(f"systemctl {command} --no-block")
    wait_for_unit_state("sample-database", "deactivating", timeout_seconds=60)
    wait_for_screen("Shutdown", "sample-database")


machine.start(allow_reboot=True)
wait_for_finished_boot()
boot_id = machine.succeed("cat /proc/sys/kernel/random/boot_id")
manager_started = machine.succeed("systemctl show -p UserspaceTimestampMonotonic --value").strip()

with subtest("a soft reboot shows the shutdown and comes back up"):
    begin_shutdown("soft-reboot")
    assert_bootvine_in_front()
    release_unit("sample-database")
    machine.connected = False
    wait_for_finished_boot()
    assert machine.succeed("cat /proc/sys/kernel/random/boot_id") == boot_id, "the kernel rebooted as well"
    assert (
        machine.succeed("systemctl show -p UserspaceTimestampMonotonic --value").strip() != manager_started
        or machine.succeed("systemctl show -p SoftRebootsCount --value").strip() == "1"
    ), "the userspace did not restart"
    assert console_level() != "1", "the kernel level was not restored"

with subtest("a reboot takes the terminal from a session that holds it"):
    start_session_holding_its_terminal()
    begin_shutdown("reboot")
    assert_shutdown_took_the_terminal_from_the_session()
    release_unit("sample-database")
    machine.connected = False
    wait_for_finished_boot()
    assert machine.succeed("cat /proc/sys/kernel/random/boot_id") != boot_id, "the kernel did not reboot"
