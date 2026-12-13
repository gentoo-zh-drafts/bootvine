import base64
import shlex
from time import monotonic, sleep

BOOTVINE_TERMINAL = 12


FOREGROUND_TERMINAL_DEVICE = ""


def read_terminal_screen(terminal_device):
    attributed, characters = machine.succeed(
        f"base64 -w0 /dev/vcsa{terminal_device}; echo; "
        f"base64 -w0 /dev/vcsu{terminal_device}"
    ).split()
    attributed = base64.b64decode(attributed)
    columns = attributed[1]
    attributes = attributed[5::2]
    text = base64.b64decode(characters).decode("utf-32-le")
    return columns, text, attributes


def text_rows(text, columns):
    return "\n".join(text[start : start + columns] for start in range(0, len(text), columns))


def read_bootvine_terminal():
    return read_terminal_screen(BOOTVINE_TERMINAL)


def bootvine_screen_text():
    columns, text, _ = read_bootvine_terminal()
    return text_rows(text, columns)


def foreground_screen_text():
    columns, text, _ = read_terminal_screen(FOREGROUND_TERMINAL_DEVICE)
    return text_rows(text, columns)


def attribute_colours(attribute, font_has_512_glyphs):
    if font_has_512_glyphs:
        return (attribute >> 1) & 0x0F, (attribute >> 5) & 0x07
    return attribute & 0x0F, (attribute >> 4) & 0x07


def assert_text_visible(font_has_512_glyphs=False):
    columns, text, attributes = read_bootvine_terminal()

    def is_hidden(character, attribute):
        foreground, background = attribute_colours(attribute, font_has_512_glyphs)
        return character != " " and foreground == background

    hidden = "".join(
        "#" if is_hidden(character, attribute) else " "
        for character, attribute in zip(text, attributes)
    )
    assert "#" not in hidden, (
        f"text drawn in its background colour, marked #:\n{text_rows(hidden, columns)}\n{text_rows(text, columns)}"
    )


SCREEN_WAIT_SCRIPT = r"""
use Encode qw(decode);
use IO::Poll qw(POLLPRI POLLERR);
use Time::HiRes qw(time);
my ($device, $timeout, @fragments) = @ARGV;
@fragments = map { decode('UTF-8', $_) } @fragments;
my $deadline = time + $timeout;
open(my $contents, '<:raw', $device) or die "open $device: $!";
my $changes = IO::Poll->new;
$changes->mask($contents => POLLPRI);
while (1) {
    sysseek($contents, 0, 0);
    my $raw = '';
    while (sysread($contents, my $chunk, 65536)) { $raw .= $chunk; }
    my $text = decode('UTF-32LE', $raw);
    exit 0 unless grep { index($text, $_) < 0 } @fragments;
    my $remaining = $deadline - time;
    exit 1 if $remaining <= 0;
    $changes->poll($remaining);
}
"""


PERL_MISSING = 127
SCREEN_READ_INTERVAL_SECONDS = 0.1


def shows_all(fragments):
    text = bootvine_screen_text()
    return all(fragment in text for fragment in fragments)


def wait_for_screen_by_reading(fragments, timeout_seconds):
    deadline = monotonic() + timeout_seconds
    while not shows_all(fragments):
        if monotonic() > deadline:
            return False
        sleep(SCREEN_READ_INTERVAL_SECONDS)
    return True


def wait_for_screen(*fragments, timeout_seconds=60):
    arguments = " ".join(
        shlex.quote(argument)
        for argument in [f"/dev/vcsu{BOOTVINE_TERMINAL}", str(timeout_seconds), *fragments]
    )
    status, _ = machine.execute(f"perl -e {shlex.quote(SCREEN_WAIT_SCRIPT)} {arguments}")
    shown = status == 0 or (
        status == PERL_MISSING and wait_for_screen_by_reading(fragments, timeout_seconds)
    )
    if not shown:
        print(bootvine_screen_text())
        print(bootvine_journal())
        raise AssertionError(f"never showed {fragments} within {timeout_seconds} s")


def foreground_terminal():
    return machine.succeed("cat /sys/class/tty/tty0/active").strip()


def assert_bootvine_in_front():
    active = foreground_terminal()
    assert active == f"tty{BOOTVINE_TERMINAL}", f"bootvine is not in front: {active}"


def bootvine_reaches_front(timeout_seconds):
    deadline = monotonic() + timeout_seconds
    while monotonic() < deadline:
        if foreground_terminal() == f"tty{BOOTVINE_TERMINAL}":
            return True
        sleep(SCREEN_READ_INTERVAL_SECONDS)
    return False


def wait_for_bootvine_message(text, occurrences=1, timeout_seconds=60):
    follow = (
        f"count=0; while IFS= read -r line; do "
        f"case \"$line\" in *{shlex.quote(text)}*) count=$((count + 1));; esac; "
        f"[ \"$count\" -ge {occurrences} ] && break; "
        f"done < <(timeout {timeout_seconds} journalctl -b -o cat -f -n all {BOOTVINE_ENTRIES}); "
        f"[ \"$count\" -ge {occurrences} ]"
    )
    status, _ = machine.execute(f"bash -c {shlex.quote(follow)}")
    if status != 0:
        print(bootvine_journal())
        raise AssertionError(f"bootvine never logged {text!r} {occurrences} times within {timeout_seconds} s")


BOOTVINE_ENTRIES = (
    "_SYSTEMD_UNIT=bootvine.service + SYSLOG_IDENTIFIER=bootvine + SYSLOG_IDENTIFIER=@bootvine"
)


def bootvine_journal():
    return machine.succeed(f"journalctl -b -o cat {BOOTVINE_ENTRIES}")


def assert_start_after_boot_skipped(start_command):
    starts_before = bootvine_journal().count("starting bootvine")
    foreground_before = foreground_terminal()
    status_output_before = manager_show_status()
    machine.succeed(start_command)
    wait_for_unit_state("bootvine", "inactive", timeout_seconds=10)
    machine.succeed("journalctl -b -o cat -u bootvine.service --grep \"Skipped due to 'exec-condition'\"")
    assert bootvine_journal().count("starting bootvine") == starts_before, f"'{start_command}' after boot ran bootvine"
    assert foreground_terminal() == foreground_before, f"'{start_command}' after boot took the console"
    status_output_after = manager_show_status()
    assert status_output_after == status_output_before, f"'{start_command}' after boot changed the status output to {status_output_after}"


def kmscon_loaded_fonts():
    status, loaded_fonts = machine.execute("journalctl -b -o cat --grep 'font_freetype: Using'")
    return loaded_fonts if status == 0 else ""


def assert_kmscon_loaded_font(face_family):
    retry(lambda _: kmscon_loaded_fonts() != "", timeout_seconds=30)
    loaded_fonts = kmscon_loaded_fonts()
    print(loaded_fonts)
    for face_style in ["Regular", "Bold"]:
        assert f"[{face_family} {face_style}]" in loaded_fonts, (
            f"kmscon did not load the {face_style} face of {face_family}"
        )


def glyph_tier_picks():
    return machine.succeed(
        f"journalctl -b -o verbose {BOOTVINE_ENTRIES} --grep 'picked glyphs' || true"
    )


def assert_glyph_tier(tier):
    retry(lambda _: "TIER=" in glyph_tier_picks(), timeout_seconds=30)
    picks = glyph_tier_picks()
    print(picks)
    assert f"TIER={tier}" in picks, f"bootvine did not draw with the {tier} glyph tier"


def terminal_font_probes():
    return machine.succeed(
        f"journalctl -b -o verbose {BOOTVINE_ENTRIES} "
        "--grep 'reading which glyphs the terminal font covers' || true"
    )


def assert_terminal_font_probed(font_name):
    retry(lambda _: "FONT=" in terminal_font_probes(), timeout_seconds=30)
    probes = terminal_font_probes()
    print(probes)
    assert f"FONT={font_name}" in probes, (
        f"bootvine did not read the glyphs of {font_name}; kmscon may have reset its environment"
    )


def bootvine_watched(phase):
    return "watching the boot" in machine.succeed(f"journalctl -b -u bootvine 'PHASE={phase}' -o cat")


def terminal_text(terminal_name):
    terminal_number = terminal_name.removeprefix("tty")
    return machine.succeed(f"tr -cd '[:print:]' < /dev/vcs{terminal_number}")


def foreground_console_text():
    return terminal_text(foreground_terminal())


def wipe_terminal(terminal_name):
    machine.succeed(f"printf '\\033c' > /dev/{terminal_name}")


STATUS_OUTPUT_MARKERS = [
    "Starting ",
    "Finished ",
    "Reached target",
    "Stopping ",
    "Stopped ",
    "[  OK  ]",
    "Deactivated ",
    "Unmount",
]


def assert_no_status_output_on(terminal_name):
    leaked_text = terminal_text(terminal_name)
    leaked_markers = [marker for marker in STATUS_OUTPUT_MARKERS if marker in leaked_text]
    assert not leaked_markers, (
        f"systemd printed status {leaked_markers} on {terminal_name} before bootvine took the console:\n"
        f"{leaked_text}"
    )


def maintenance_shell_shown(mode):
    shown = foreground_console_text()
    return f"{mode} mode" in shown or "root account is locked" in shown
