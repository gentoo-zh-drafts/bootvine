machine.start()
wait_for_screen("passphrase")
machine.send_chars(f"{PASSPHRASE}\n")
machine.wait_for_unit("systemd-cryptsetup@secret.service")

run_systemctl("start --no-block unanswered-prompt")
wait_for_screen("Unanswered passphrase")
assert_bootvine_in_front()
release_unit("initrd-switch-hold")
machine.switch_root()

wait_for_held_boot()
assert "Unanswered passphrase" not in bootvine_screen_text(), "the prompt outlived the initrd that asked it"
assert_text_visible(font_has_512_glyphs=True)
machine.fail("ls /run/systemd/ask-password/ask.*")
release_held_boot()
assert console_level() != "1", "the kernel level was not restored"
machine.succeed("test -e /dev/mapper/secret")
