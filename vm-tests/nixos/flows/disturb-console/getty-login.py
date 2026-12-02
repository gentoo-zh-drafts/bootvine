FOREIGN_WRITE_ATTEMPTS = 3


def painted_over_in_time(is_painted_over):
    deadline = monotonic() + 5
    while monotonic() < deadline:
        if is_painted_over():
            return True
        sleep(SCREEN_READ_INTERVAL_SECONDS)
    return False


def assert_painted_over(escape_sequence, is_painted_over):
    for _ in range(FOREIGN_WRITE_ATTEMPTS):
        machine.succeed(f"printf '{escape_sequence}' > /dev/tty{BOOTVINE_TERMINAL}")
        if painted_over_in_time(is_painted_over):
            return
    raise AssertionError(f"never painted over {escape_sequence}:\n{bootvine_screen_text()}")


machine.start()
wait_for_held_boot()

with subtest("a switch to another terminal is taken back"):
    for attempt in range(3):
        machine.succeed("chvt 1")
        retry(lambda _: foreground_terminal() == f"tty{BOOTVINE_TERMINAL}", timeout_seconds=30)
    wait_for_screen("Stage 2", "Boot held for the check")

with subtest("a raised kernel level is quieted at the next boot change"):
    machine.succeed("echo 7 > /proc/sys/kernel/printk")
    machine.succeed("systemctl start short-probe")
    retry(lambda _: console_level() == "1", timeout_seconds=30)

with subtest("foreign writes are painted over"):
    for text in ["FIRST FOREIGN WRITE", "SECOND FOREIGN WRITE"]:
        assert_painted_over(f"\\033[10;3H{text}", lambda text=text: text not in bootvine_screen_text())

with subtest("a full clear by another program is painted over"):
    assert_painted_over("\\033[2J", lambda: shows_all(["Stage 2", "Boot held for the check"]))

with subtest("a stopped viewer catches up"):
    machine.succeed("systemctl kill --signal=SIGSTOP bootvine")
    machine.succeed("systemctl start short-probe", "chvt 1")
    machine.succeed("systemctl kill --signal=SIGCONT bootvine")
    retry(lambda _: foreground_terminal() == f"tty{BOOTVINE_TERMINAL}", timeout_seconds=30)
    wait_for_screen("Boot held for the check")

assert_text_visible(font_has_512_glyphs=True)
release_held_boot()
assert console_level() != "1", "the kernel level was not restored"
