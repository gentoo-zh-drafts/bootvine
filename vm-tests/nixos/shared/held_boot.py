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
