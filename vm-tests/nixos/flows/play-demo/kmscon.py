recording = ScreenRecording(machine)
machine.start()
recording.start()

machine.wait_for_unit("scripted-demo-in-kmscon.service")
assert_kmscon_loaded_font("JetBrainsMono NFM")
machine.sleep(6)
machine.screenshot("kmscon-demo-running")
machine.sleep(6)
machine.screenshot("kmscon-demo-settled")
demo_journal = machine.succeed("journalctl -b -o cat -u scripted-demo-in-kmscon")
print(demo_journal)
assert unit_state("scripted-demo-in-kmscon") != "failed", "the scripted demo failed in kmscon"
assert "panicked" not in demo_journal, "the scripted demo panicked"
recording.stop()
