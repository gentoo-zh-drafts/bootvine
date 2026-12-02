machine.start()
wait_for_held_boot()
first_pid = viewer_pid()

with subtest("a reload of the manager keeps the tree"):
    machine.succeed("systemctl daemon-reload")
    wait_for_screen("Stage 2", "Boot held for the check")

with subtest("a re-executed manager is followed again"):
    machine.succeed("systemctl start --no-block finishing-during-restart")
    wait_for_screen("finishing-during-restart")
    machine.succeed("touch /run/finish-during-restart")
    watches_before = bootvine_journal().count("watching the boot")
    machine.succeed("systemctl daemon-reexec")
    wait_for_bootvine_message("watching the boot", occurrences=watches_before + 1)
    wait_for_screen("Stage 2", "Boot held for the check")
    wait_for_show_status("no")

with subtest("repeated re-executions do not lose the feed"):
    machine.succeed("systemctl daemon-reexec", "systemctl daemon-reexec", "systemctl daemon-reload")
    wait_for_screen("Stage 2", "Boot held for the check")

with subtest("failures after the restarts are explained"):
    machine.succeed("systemctl start --no-block failing-after-restart")
    wait_for_screen("failing-after-restart  exited with status 3", "no carrier on uplink")

assert viewer_pid() == first_pid, "the viewer did not survive the restarts of the manager"
wait_for_show_status("no")
release_boot()
assert_no_panic()
machine.succeed('test "$(systemctl show -p Result --value bootvine)" = success')

with subtest("a forged run record does not crash the health report"):
    machine.succeed("printf 'MESSAGE=starting bootvine\\n' | logger --journald")
    machine.succeed("journalctl --sync")
    status, report = machine.execute("bootvine health 2>&1")
    print(report)
    assert status != 101 and "panicked" not in report, "bootvine health crashed on a forged record"
    assert "VERSION" in report, "bootvine health did not name the missing field"
