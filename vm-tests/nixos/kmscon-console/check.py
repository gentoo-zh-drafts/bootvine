def unit_state(unit):
    return machine.succeed(f"systemctl is-active {unit} || true").strip()


def kmscon_runs_bootvine():
    status, main_command = machine.execute(
        "cat /proc/$(systemctl show --property MainPID --value bootvine.service)/comm"
    )
    return status == 0 and main_command.strip() == "kmscon"


def kmscon_runs_shutdown():
    status, main_command = machine.execute(
        "cat /proc/$(systemctl show --property MainPID --value bootvine-shutdown.service)/comm"
    )
    return status == 0 and main_command.strip() == "kmscon"


def assert_nerd_font_glyphs():
    glyphs = machine.succeed(f"journalctl -b -o verbose {BOOTVINE_ENTRIES} --grep 'picked glyphs' || true")
    print(glyphs)
    assert "DONE=\uf00c" in glyphs, "did not pick the Nerd Font check mark"
    assert "SEPARATOR=\ue0b1" in glyphs, "did not pick the powerline separator"
    assert "ICONS=Covered" in glyphs, "did not pick the Nerd Font icons"


def assert_kmscon_font_engine():
    engines = machine.succeed("journalctl -b -o cat --grep 'font engine' || true")
    print(engines)
    assert "font engine [8x16]" not in engines, "kmscon fell back to its built-in bitmap font"


recording = ScreenRecording(machine)
machine.start()
recording.start()

retry(lambda _: kmscon_runs_bootvine(), timeout_seconds=60)
assert_bootvine_in_front()
machine.wait_for_text("Slow hardware probe")
machine.screenshot("kmscon-initrd")
assert_kmscon_font_engine()
assert_nerd_font_glyphs()
machine.succeed("touch /run/release-initrd-hardware-probe")
machine.switch_root()

assert_bootvine_in_front()
machine.screenshot("kmscon-stage-2")

retry(lambda _: unit_state("bootvine") == "inactive", timeout_seconds=60)
journal = bootvine_journal()
print(journal)
assert "handing the console over" in journal, "never handed the console over"
assert foreground_terminal() != f"tty{BOOTVINE_TERMINAL}", "kmscon kept the console without a display manager"
machine.wait_until_tty_matches("1", "login: ")

machine.succeed("systemctl poweroff --no-block")
retry(lambda _: unit_state("sample-database") == "deactivating", timeout_seconds=60)
retry(lambda _: kmscon_runs_shutdown(), timeout_seconds=60)
assert_bootvine_in_front()
machine.wait_for_text("sample-database")
machine.screenshot("kmscon-shutdown")
machine.succeed("touch /run/release-sample-database")
machine.wait_for_shutdown()
recording.stop()
