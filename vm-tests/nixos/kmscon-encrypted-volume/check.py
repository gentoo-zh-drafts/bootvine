def kmscon_runs_bootvine():
    status, main_command = machine.execute(
        "cat /proc/$(systemctl show --property MainPID --value bootvine.service)/comm"
    )
    return status == 0 and main_command.strip() == "kmscon"


def picked_glyphs():
    return machine.succeed(
        f"journalctl -b -o verbose {BOOTVINE_ENTRIES} --grep 'picked glyphs' || true"
    )


recording = ScreenRecording(machine)
machine.start()
recording.start()

retry(lambda _: kmscon_runs_bootvine(), timeout_seconds=60)
assert_bootvine_in_front()
wait_for_bootvine_message("asking for a password")
machine.wait_for_text("passphrase")
machine.screenshot("kmscon-passphrase")
glyphs = picked_glyphs()
print(glyphs)
assert "STAGE_CURRENT=" in glyphs, "bootvine never logged the glyphs it picked"
assert "STAGE_CURRENT=◆" not in glyphs, "picked a stage mark Lilex lacks"
assert "RUNNING_MARK=►" not in glyphs, "picked a running mark Lilex lacks"
assert "ICONS=Missing" in glyphs, "picked Nerd Font icons Lilex lacks"
machine.send_chars("not the passphrase\n")
wait_for_bootvine_message("answered a password prompt")
wait_for_bootvine_message("asking for a password", occurrences=2)
AZERTY_KEYS = str.maketrans({"a": "q", "q": "a", "z": "w", "w": "z", "m": ";"})
machine.send_chars(PASSPHRASE.translate(AZERTY_KEYS) + "\n")
machine.wait_for_unit("systemd-cryptsetup@secret.service", timeout=60)
machine.switch_root()
machine.wait_for_unit("multi-user.target")

machine.succeed("test -e /dev/mapper/secret")
journal = bootvine_journal()
print(journal)
assert journal.count("answered a password prompt") == 2, "did not answer both attempts itself"
recording.stop()
