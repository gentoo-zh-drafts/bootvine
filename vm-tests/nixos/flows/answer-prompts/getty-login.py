def ask_passphrase(unit, *options):
    arguments = " ".join(shlex.quote(option) for option in options)
    machine.succeed(
        f"systemd-run --no-ask-password --unit={unit} --property=StandardOutput=file:/run/{unit}.answer "
        f"systemd-ask-password --no-tty {arguments} 'Passphrase for {unit}'"
    )


def answer_of(unit):
    return machine.succeed(f"cat /run/{unit}.answer").strip()


def wait_for_answer(unit, expected):
    try:
        retry(lambda _: answer_of(unit) == expected, timeout_seconds=30)
    except Exception:
        raise AssertionError(f"{unit} got {answer_of(unit)!r} instead of {expected!r}")


def assert_screen_never_shows(fragments, seconds):
    deadline = monotonic() + seconds
    while monotonic() < deadline:
        shown = bootvine_screen_text()
        leaked = [fragment for fragment in fragments if fragment in shown]
        assert not leaked, f"the screen shows {leaked} while typing:\n{shown}"
        sleep(SCREEN_READ_INTERVAL_SECONDS)


def wait_until_gone(text):
    retry(lambda _: text not in bootvine_screen_text(), timeout_seconds=30)


machine.start()
wait_for_held_boot()

with subtest("typing is masked and q does not quit"):
    ask_passphrase("masked", "--timeout=0")
    wait_for_screen("Passphrase for masked")
    machine.send_chars("quick")
    wait_for_screen("*****")
    assert "quick" not in bootvine_screen_text(), "a masked passphrase is readable"
    machine.send_chars("\n")
    wait_for_answer("masked", "quick")
    wait_until_gone("Passphrase for masked")

with subtest("an echoed answer is readable while typing"):
    ask_passphrase("echoed", "--timeout=0", "--echo=yes")
    wait_for_screen("Passphrase for echoed")
    machine.send_chars("visible")
    wait_for_screen("visible")
    machine.send_chars("\n")
    wait_for_answer("echoed", "visible")
    wait_until_gone("Passphrase for echoed")

with subtest("a silent answer shows nothing while typing"):
    ask_passphrase("silent", "--timeout=0", "--echo=no")
    wait_for_screen("Passphrase for silent")
    machine.send_chars("hidden")
    assert_screen_never_shows(["hidden", "*" * len("hidden")], seconds=2)
    machine.send_key("ret")
    wait_for_answer("silent", "hidden")
    wait_until_gone("Passphrase for silent")

with subtest("a prompt whose asker dies gives way to the next"):
    ask_passphrase("first", "--timeout=0")
    wait_for_screen("Passphrase for first")
    ask_passphrase("second", "--timeout=0")
    machine.send_chars("half typed")
    wait_for_screen("*" * len("half typed"))
    run_systemctl("kill --signal=SIGKILL first")
    wait_for_screen("Passphrase for second")
    wait_until_gone("Passphrase for first")
    machine.send_chars("second answer\n")
    wait_for_answer("second", "second answer")

with subtest("a prompt past its time limit disappears"):
    ask_passphrase("limited", "--timeout=4")
    wait_for_screen("Passphrase for limited")
    wait_until_gone("Passphrase for limited")

with subtest("three prompts are answered in turn"):
    for unit in ["one", "two", "three"]:
        ask_passphrase(unit, "--timeout=0")
    for _ in range(3):
        retry(lambda _: "Passphrase for " in bootvine_screen_text(), timeout_seconds=30)
        shown = next(unit for unit in ["one", "two", "three"] if f"Passphrase for {unit}" in bootvine_screen_text())
        machine.send_chars(f"{shown} answer\n")
        wait_for_answer(shown, f"{shown} answer")
        wait_until_gone(f"Passphrase for {shown}")

with subtest("a prompt survives a restart of the manager"):
    ask_passphrase("reexec", "--timeout=0")
    wait_for_screen("Passphrase for reexec")
    run_systemctl("daemon-reexec")
    machine.send_chars("after reexec\n")
    wait_for_answer("reexec", "after reexec")

with subtest("the console agent takes over the prompt of a killed viewer"):
    ask_passphrase("orphaned", "--timeout=0")
    wait_for_screen("Passphrase for orphaned")
    run_systemctl("kill --signal=SIGKILL bootvine")
    wait_for_viewer_state("failed")
    retry(
        lambda _: "Starting password query on /dev/tty12" in machine.succeed("journalctl -b -o cat"),
        timeout_seconds=30,
    )
    machine.send_chars("typed at the agent\n")
    retry(
        lambda _: answer_of("orphaned").endswith("typed at the agent"),
        timeout_seconds=30,
    )

with subtest("a fresh viewer attaches once the prompt is answered"):
    machine.succeed("systemctl reset-failed bootvine", "systemctl start bootvine")
    wait_for_held_boot()

release_held_boot()
