machine.start()
wait_for_held_boot()
level_before_bootvine = machine.succeed("cat /run/bootvine/kernel-console-level").strip()


def assert_console_returned():
    wait_for_show_status("yes")
    assert console_level() == level_before_bootvine, f"the kernel level was not restored: {console_level()}"


def restart_viewer():
    machine.succeed("systemctl reset-failed bootvine || true", "systemctl start bootvine")
    wait_for_held_boot()


with subtest("the quit key gives the console back at once"):
    machine.send_key("q")
    wait_for_viewer_state("inactive")
    assert_console_returned()
    assert foreground_terminal() != f"tty{BOOTVINE_TERMINAL}", "bootvine kept the console after q"

with subtest("a viewer started mid-boot attaches again"):
    restart_viewer()

with subtest("stopping the unit gives the console back"):
    machine.succeed("systemctl stop bootvine")
    assert_console_returned()

with subtest("an aborted viewer gives the console back"):
    restart_viewer()
    machine.succeed("systemctl kill --signal=SIGABRT bootvine")
    wait_for_viewer_state("failed")
    assert_console_returned()

with subtest("a terminated viewer gives the console back"):
    restart_viewer()
    machine.succeed(f"kill -TERM {viewer_pid()}")
    wait_for_viewer_state("inactive")
    assert_console_returned()

with subtest("the boot still finishes under a fresh viewer"):
    restart_viewer()
    release_boot()
assert_no_panic()
