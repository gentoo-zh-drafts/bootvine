LOGIN_LIMIT_SECONDS = 10


def guest_uptime():
    return float(machine.succeed("cut -d' ' -f1 /proc/uptime"))


def session_opened():
    return machine.execute("loginctl list-sessions --no-legend | grep sample-user | grep -q user")[0] == 0


machine.start()
machine.wait_until_succeeds("pgrep -f gnome-shell", timeout=300)
machine.wait_for_text("sample-user", timeout=300)
greeter_visible_at = guest_uptime()
assert foreground_terminal() != f"tty{BOOTVINE_TERMINAL}", "bootvine is in front of the visible greeter"
machine.screenshot("gdm-greeter")

while not session_opened() and guest_uptime() - greeter_visible_at < LOGIN_LIMIT_SECONDS:
    machine.send_key("ret")
    machine.succeed("sleep 1")
    machine.send_chars("sample-user\n")
    machine.execute("timeout 3 sh -c 'until loginctl list-sessions --no-legend | grep sample-user | grep -q user; do sleep 0.2; done'")

login_seconds = guest_uptime() - greeter_visible_at
print(f"the session opened {login_seconds:.1f} s after the greeter was visible")
print(bootvine_journal())
assert session_opened(), f"could not log in within {LOGIN_LIMIT_SECONDS} s of seeing the greeter"
