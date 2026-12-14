# Guide

What bootvine shows on the console, part by part, with the recordings that go
with each. The GIFs come from the [scripted demos](#scripted-demos); the WebP
animations are real boots of the [sample machines](#sample-machines), recorded
by their [VM checks](development.md#tests).

Out of the box, bootvine draws on the kernel console with its bitmap font.
Some recordings show the optional [kmscon](kmscon.md) look instead, so each
says which terminal and font drew it; [marks per font](#marks-per-font) lists
what differs.

## systemd and OpenRC

| | systemd | OpenRC |
| --- | --- | --- |
| [Boot](#booting-through-the-initrd) | from the initrd through stage 2 with a systemd initrd; [stage 2 only otherwise](#without-a-systemd-initrd) | stage 2 only, since OpenRC runs nothing in the initramfs |
| [Resume from hibernation](#resuming-from-hibernation) | yes, with a systemd initrd | no |
| [Shutdown](#shutdown), poweroff and reboot | yes | no |
| [Passphrase prompts](#passphrase-prompts) | answered in place | steps aside to the prompt |
| [Failures](#failures) | with the unit's last journal lines | without a reason line, since OpenRC keeps no journal |

## Reading the screen

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/boot-on-vt.gif" width="691" alt="A boot through the initrd into stage 2, with one failed unit, in the kernel console's look">

_`boot-on-vt` demo · the kernel console's look, with Terminus's glyphs and 16 colours._

From top to bottom:

1. **The header**: the host name, the system and its generation on NixOS
   (otherwise the `PRETTY_NAME` from `os-release`), and the kernel. Once a
   stage has finished, the total time since the kernel started sits on the
   right.
2. **The stages**: each finished stage, such as `Initrd`, with how long it
   took, how many units finished in it and how many of them failed. The stage
   still running is the last line, ending in `Running`.
3. **The tree** of units with a pending job. Each unit is nested under the unit
   waiting on it, and the milestone targets (`sysinit.target`, `basic.target`,
   `multi-user.target`, `graphical.target`) open the levels:
   - each target shows whether its stage is being worked on, still to come
     or reached, and each unit whether it is running, waiting, finished in
     the last couple of seconds (`keep-finished-units-for`) or failed; the
     marks are in [marks per font](#marks-per-font);
   - a failed unit in bold red broke or timed out; dimmed red failed only
     because a unit it needed did;
   - the `Running` column counts up while a unit runs, and after 5 seconds the
     `Timeout` column shows the limit systemd will stop it at, red once it
     is passed;
   - a unit waiting on exactly one other, which waits on exactly one other,
     folds into one row joined by `─`; mounts and devices show their
     description instead of their unit name.

   When the tree is taller than the screen, finished and waiting rows give way
   first, and a last line counts the units left out.
4. **The Failed units panel**, only once a unit broke or timed out; see
   [failures](#failures).
5. **The timeline**, in the room left below the tree: the milestones reached,
   with how many units they took, the slowest finished units (up to five, and
   none shorter than `hide-runs-shorter-than`) and the units still running,
   as bars against seconds since the kernel started. A `│` marks the switch
   from the initrd to the real root.
6. **The footer**: the units done, running, waiting and failed so far.

### Marks per font

bootvine asks which glyphs the font has and draws with the richest of four
glyph sets the font covers completely, never mixing two:

| Meaning | Code page: console bitmap font (default) | Unicode: [kmscon](kmscon.md), TrueType font | Nerd Font: kmscon, Nerd Font "Mono" variant |
| --- | --- | --- | --- |
| stage being worked on | `■` | `●` | filled circle icon |
| stage still to come | `·` | `○` | hollow circle icon |
| stage reached, unit finished | `+` | `√` | check icon |
| unit running | `[\|]`, spinning `\| / - \` | `[\|]`, spinning `\| / - \` | a round spinner |
| unit waiting | `[ ]` | `[ ]` | pause icon |
| unit failed | `[x]` | `[×]` | cross icon |
| tree lines | `├─ └─` | `├─ ╰─` | `├─ ╰─` |

A font that covers none of these sets completely gets the ASCII set: `*` and
`o` stage marks, `+` and `x`, `#` bars and `|- `\`-` tree lines. A Nerd Font
also puts icons in the header, before unit kinds such as sockets and mounts,
and in the passphrase prompt, and divides the header with powerline segments.

## Booting through the initrd

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/greetd-login.webp" width="640" alt="A NixOS machine booting through the initrd into stage 2, handing over to a tuigreet login, then powering off">

_`greetd-login` machine · virtual terminal, Terminus bitmap font._

The `greetd-login` machine boots with a held hardware probe in the initrd,
slow units in stage 2 and one failing unit, hands over to its tuigreet login
and powers off. With a systemd initrd, bootvine starts about a second after
the kernel:

- **The initrd stage**: udev settling, the root device and its file systems
  under `initrd.target`.
- **The switch to the real root**: the initrd moves into the stages at the
  top, with its time and unit count, and the tree starts again under the
  default target. Until the new manager answers, the stage line says it is
  waiting for it. The timeline keeps the initrd's runs, left of the `│`.
- **Stage 2** up to `graphical.target`.
- **The handover**: bootvine hands the console back once the default target is
  reached, or earlier, once the display manager has switched to its own
  terminal.

How bootvine gets in that early and survives the switch is in
[architecture](architecture.md#starting-in-the-initrd).

### Without a display manager

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/kmscon-getty-login.webp" width="640" alt="The same boot drawn by kmscon in a Nerd Font, ending at a text login, then powering off">

_`kmscon-getty-login` machine · [kmscon](kmscon.md), JetBrainsMono Nerd Font Mono._

The `kmscon-getty-login` machine boots the same units without greetd. With no display manager to wait for, bootvine hands the console back as soon
as the default target is reached, and the text login on `tty1` comes
forward.

### Without a systemd initrd

An initrd without systemd, such as one built by initramfs-tools, has no units
for bootvine to follow. The initrd's lines scroll past as usual, and bootvine
starts in
stage 2, from `sysinit.target` on.

## Resuming from hibernation

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/hibernation-swap.webp" width="640" alt="The tree held still during a resume, with the kernel's image loading progress in a band across the middle of the screen">

_`hibernation-swap` machine · virtual terminal, Terminus bitmap font._

Resuming from hibernation looks different from a boot, because the kernel
freezes every process before it loads the image, bootvine included. The tree
stops moving, and a band across the middle of the screen shows the kernel's own
progress:

```
─── Looking for a hibernated session ─────────────────────────────
PM: Image loading progress:  60%

──────────────────────────────────────────────────────────────────
```

The text comes straight from the kernel, which is why it is a line of text and
not a bar. The screen stays like this until the restored system takes over.
Bootvine does not draw again, because the restore replaces it along with the
rest of the boot kernel's memory.

The last lines show how the time was spent. `Read ... in N seconds` is the
image load. `Suspending console(s)` means the load has finished and the kernel
is about to jump into the restored system. If the screen stays on that line for
a long time, the wait is the restored kernel bringing devices back up, not the
disk.

With no image to restore, `systemd-hibernate-resume` finishes at once and the
band disappears. Some kernel console setups
switch to a blank terminal for the load; the same lines then appear there.

## Shutdown

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/shutdown-on-vt.gif" width="691" alt="A poweroff: units stopping under the targets waiting on them">

_`shutdown-on-vt` demo · the kernel console's look, with Terminus's glyphs and 16 colours._

On a poweroff, reboot or halt the tree turns around:

- its root is the target being reached, such as `poweroff.target`;
- each unit being stopped sits under the units that have to stop before it,
  so the unit holding up the shutdown is at the bottom of its branch;
- `shutdown.target`, `umount.target` and `final.target` open the levels;
- the screen stays until systemd hands over to `systemd-shutdown`.

## Passphrase prompts

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/kmscon-luks-volume.webp" width="640" alt="A LUKS passphrase prompt drawn by kmscon over the initrd tree, a wrong answer, then the unlock">

_`kmscon-luks-volume` machine · [kmscon](kmscon.md), a TrueType font without Nerd Font glyphs._

The `kmscon-luks-volume` machine asks for a LUKS passphrase in the
initrd, under kmscon with a French keyboard layout; its recording shows a
wrong answer, then the right one.

When a unit asks for a passphrase, such as `systemd-cryptsetup@….service`
unlocking a [LUKS](https://gitlab.com/cryptsetup/cryptsetup) volume, the
question floats over a dimmed tree:

- typing shows one mark per character;
- `Enter` sends it, and the popup says it is checking;
- after a wrong passphrase, the unit asks again and the popup opens empty;
- once unlocked, the popup closes and the boot carries on.

If another password agent, such as Plymouth's, was already asking when
bootvine started, bootvine waits behind it.

## Failures

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/failing-units.webp" width="640" alt="Units failing one after another, each landing in the Failed units panel with its telling journal line and reason">

_`failing-units` machine · virtual terminal, Terminus bitmap font._

A unit that broke or timed out gets one row in the Failed units panel, newest
first:

- **The telling line**: the unit's newest error from this boot's journal, else
  its newest warning, else its last message. These are the lines
  `journalctl -u` shows, without systemd's own "Starting…" and
  "Failed with result…" lines.
- **The reason**, dimmed at the end: why systemd says it failed, such as
  `status 2`, `SIGSEGV`, `timed out`, `restart limit` or `status 203` (systemd
  could not run the command). A service that reported a status with
  `sd_notify` adds it, as in `status 1: Cannot reach database`. A unit without
  journal lines shows only the reason. On a narrow screen the reason gives way
  first.
- **Out of room**: a last line counts the failures that do not fit.
- **What stays out**: a unit that failed only because one it needed did stays
  dimmed in the tree, so the panel points at the unit that actually broke.
  The footer counts both.

Failures from the initrd stay in the panel after the switch to the real root.
In the `failing-units` machine, every kind of failure systemd reports happens one
after another.

## Leaving the tree

`q`, `Ctrl-C` or `Esc` closes the tree during a boot or shutdown and gives the
console back with systemd's status lines, for when bootvine misbehaves or you
want to see what a stuck boot is doing. While a passphrase prompt is open, keys
go to the prompt instead.

These keys cannot help if bootvine itself has hung, because it reads them in
the same loop that draws the screen.

## Trying it

Neither of these touches your system's boot.

### Scripted demos

Play a scripted boot, poweroff and passphrase prompt in your terminal, with
[Rust](https://www.rust-lang.org/tools/install) installed:

```sh
git clone https://codeberg.org/wvhulle/bootvine.git
cd bootvine
cargo run --example boot-on-vt
cargo run --example shutdown-on-vt
cargo run --example luks-unlock-on-vt
```

`q` quits. The encrypted root unlocks with the passphrase `demo`; `Esc` quits
while it asks. These are the scenarios the animations above were recorded
from. The `-on-vt` examples draw the kernel console's look. If your terminal
uses a Nerd Font "Mono" variant, run `boot-on-kmscon`, `shutdown-on-kmscon` or
`luks-unlock-on-kmscon` to see the [kmscon](kmscon.md) look instead.

### Sample machines

Each sample machine boots in a [QEMU](https://www.qemu.org) window with
[Nix](https://nixos.org/download/), and logs in as root at the end. `poweroff`
shows the shutdown.

| Run | Shows | Drawn in | Section |
| --- | --- | --- | --- |
| `nix run .#sample-vm-greetd-login` | slow units in the initrd and stage 2, one failing unit, and the handover to a tuigreet login | virtual terminal, Terminus | [booting through the initrd](#booting-through-the-initrd) |
| `nix run .#sample-vm-getty-login` | the same units without a display manager, handing over at the default target | virtual terminal, Terminus | [without a display manager](#without-a-display-manager) |
| `nix run .#sample-vm-luks-volume` | a LUKS volume unlocked in the initrd; the passphrase is `sample passphrase` | virtual terminal, Terminus | [passphrase prompts](#passphrase-prompts) |
| `nix run .#sample-vm-required-luks-volume` | a LUKS volume the initrd needs; a wrong passphrase drops to emergency mode, which bootvine leaves to the shell | virtual terminal, Terminus | |
| `nix run .#sample-vm-hibernation-swap` | a swap disk to hibernate to; run `systemctl hibernate`, then start the machine again | virtual terminal, Terminus | [resuming from hibernation](#resuming-from-hibernation) |
| `nix run .#sample-vm-failing-units` | a firmware failure in the initrd, then units that exit with an error, crash, time out, cannot be run, restart too often, report a status, die after starting, and one that fails only through its dependency | virtual terminal, Terminus | [failures](#failures) |
| `nix run .#sample-vm-kmscon-getty-login` | the getty login machine's units, drawn by kmscon | kmscon, JetBrainsMono Nerd Font Mono | [without a display manager](#without-a-display-manager) |
| `nix run .#sample-vm-kmscon-luks-volume` | the LUKS volume under kmscon with a French keyboard layout; the passphrase is `sample passphrase`, typed in the AZERTY layout | kmscon, TrueType font without Nerd Font glyphs | [passphrase prompts](#passphrase-prompts) |

Each machine keeps its disk in `~/.cache/bootvine-<machine>.qcow2`; delete it
to start fresh. The machines live in `vm-tests/nixos/machines/`; the flows that
drive and record them are in `vm-tests/nixos/flows/`.
