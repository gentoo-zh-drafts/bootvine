def wait_for_held_boot():
    wait_for_screen("Stage 2", "Boot held for the check")
    assert_bootvine_in_front()
    wait_for_show_status("no")


def release_held_boot():
    release_unit("boot-hold")
    wait_for_viewer_state("inactive")
    machine.wait_until_tty_matches("1", "login: ")


def assert_no_panic():
    journal = bootvine_journal()
    print(journal)
    assert "panicked" not in journal, "bootvine panicked"


def bootvine_panics_on_console():
    return [
        line
        for line in machine.get_console_log().splitlines()
        if "bootvine" in line and "panicked" in line
    ]


def assert_no_panic_after_flow():
    if machine.booted:
        assert_no_panic()
    panic_lines = bootvine_panics_on_console()
    assert not panic_lines, "bootvine panicked:\n" + "\n".join(panic_lines)
