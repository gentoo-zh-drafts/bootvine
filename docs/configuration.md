# Configuration

Every setting has a default, so bootvine needs no configuration. To change
some, set only those keys, in `/etc/bootvine.toml` or, on NixOS, in
`services.bootvine.settings`. Where they go and how they reach the initramfs
is on the page for your system: [NixOS](install/nixos.md#configure),
[Arch Linux](install/arch-linux.md#configure),
[from source](install/from-source.md#configure) or
[OpenRC](install/openrc.md#configure).

## Defaults

`bootvine defaults` prints every key with its default as TOML, and
`bootvine defaults --format nix` prints the same as a Nix attribute set:

```toml
[colors.header]
origin = 15
separators = 8
total-time = 15
segment-text = 0
host-background = 7
system-background = 3
generation-background = 6
kernel-background = 2

[colors.stages]
branches = 8
finished-label = 7
finished-time = 2
unit-count = 7
failed-count = 9
current = 3

[colors.tree]
branches = 8
columns = 8
target = 6
current-stage = 3
reached-stage = 2
running-unit = 15
running-marker = 3
waiting-unit = 7
waiting-marker = 7
finished-unit = 8
finished-marker = 2
failed-unit = 9
overflow = 7

[colors.timeline]
rule = 8
title = 7
axis = 8
milestone = 6
finished = 2
finished-label = 7
failed = 9
queued-bar = 7
running = 3
running-label = 15

[colors.failures]
rule = 8
title = 9
unit = 9
error-line = 1
warning-line = 3
log = 7
reason = 8
overflow = 8

[colors.footer]
rule = 8
done = 2
running = 3
waiting = 7
failed = 9
no-failures = 7

[colors.password]
frame = 3
message = 15
hint = 8
checking = 7
backdrop = 8

[timing]
keep-finished-units-for = "2s"
hide-runs-shorter-than = "1s"
keep-final-frame-for = "1s"
wait-for-display-manager = "10s"
```

## Colours

bootvine draws with the 16 colours of its terminal's palette. Each part of
the screen gets a palette slot, a number from `0` to `15`, and the terminal
decides what colour that slot shows. To recolour one part, set its key in
`[colors.<part>]`:

```toml
[colors.tree]
running-marker = 11
failed-unit = 13
```

To change the whole look, change the terminal's palette, as
[Setting the 16 colours](#setting-the-16-colours) describes per system.

| Table | Part |
| --- | --- |
| `header` | the top line with the origin and total time |
| `stages` | the finished stages, such as the initrd |
| `tree` | the unit tree |
| `timeline` | the timeline of the slowest units |
| `failures` | each failed unit's telling journal line, coloured by severity, and its reason |
| `footer` | the tallies of done, running, waiting and failed units |
| `password` | the passphrase popup |

With a Nerd Font, the header draws the host, system, generation and kernel as
powerline segments on their `*-background` slots. With a 512-glyph console
font the virtual terminal shows only slots 0 to 7, so bootvine draws slots
9 to 14 as slots 1 to 6, and slots 8 and 15 as slot 7.

### Setting the 16 colours

Each terminal sets its palette in its own way, by slot number or by name:

| Slot | Usual name | kmscon key | | Slot | Usual name | kmscon key |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | black | `palette-black` | | 8 | bright black | `palette-dark-grey` |
| 1 | red | `palette-red` | | 9 | bright red | `palette-light-red` |
| 2 | green | `palette-green` | | 10 | bright green | `palette-light-green` |
| 3 | yellow | `palette-yellow` | | 11 | bright yellow | `palette-light-yellow` |
| 4 | blue | `palette-blue` | | 12 | bright blue | `palette-light-blue` |
| 5 | magenta | `palette-magenta` | | 13 | bright magenta | `palette-light-magenta` |
| 6 | cyan | `palette-cyan` | | 14 | bright cyan | `palette-light-cyan` |
| 7 | white | `palette-light-grey` | | 15 | bright white | `palette-white` |

`console.colors` and the `vt.default_*` kernel parameters list the slots in
this order.

The colours are set where the terminal is set up, not in bootvine, and the
login consoles after boot get them too.

#### NixOS, virtual terminal

`console.colors` takes the 16 slots in order, as `rrggbb`:

```nix
console.colors = [
  "2e3440" "bf616a" "a3be8c" "ebcb8b" "81a1c1" "b48ead" "88c0d0" "e5e9f0"
  "4c566a" "bf616a" "a3be8c" "ebcb8b" "81a1c1" "b48ead" "8fbcbb" "eceff4"
];
```

NixOS sets them on the kernel command line, so they also hold in the initrd.
With [Stylix](https://github.com/nix-community/stylix), its `console` target
fills `console.colors` from your base16 scheme.

#### NixOS, kmscon

bootvine's kmscon takes its settings from `services.kmscon.config`. Pick one of
kmscon's built-in palettes, such as `solarized`, `soft-black`, `base16-dark`
or `vga`:

```nix
services.kmscon.config.palette = "solarized";
```

or set `custom` and give each slot as `r,g,b`, with the kmscon keys from
the table:

```nix
services.kmscon.config = {
  palette = "custom";
  palette-black = "46,52,64";
  palette-light-grey = "229,233,240";
  palette-light-red = "191,97,106";
  palette-background = "46,52,64";
  palette-foreground = "229,233,240";
};
```

Colours you leave out keep kmscon's defaults. With
`services.bootvine.kmscon.configFormat = "toml"` the module writes these into
the `[palette]` table of `kmscon.toml` for you. With Stylix, its `kmscon`
target sets the whole custom palette from your base16 scheme.

#### Arch Linux and other distributions, virtual terminal

Add the `vt.default_red`, `vt.default_grn` and `vt.default_blu` kernel
parameters to your boot loader entry: each is 16 comma-separated decimal
values, one per slot in order. For the Nord palette above:

```text
vt.default_red=46,191,163,235,129,180,136,229,76,191,163,235,129,180,143,236
vt.default_grn=52,97,190,203,161,142,192,233,86,97,190,203,161,142,188,239
vt.default_blu=64,106,140,139,193,173,208,240,106,106,140,139,193,173,187,244
```

With systemd-boot, append them to the `options` line in
`/boot/loader/entries/*.conf`; with GRUB, to `GRUB_CMDLINE_LINUX` in
`/etc/default/grub`, then run `sudo grub-mkconfig -o /boot/grub/grub.cfg`.
The kernel reads them before the initramfs runs, so the initramfs needs no
rebuild. On OpenRC systems the same parameters apply.

#### Other distributions, kmscon

The [kmscon drop-ins](kmscon.md#on-other-distributions) start kmscon with its
default configuration directory, usually `/etc/kmscon`, so it reads
`/etc/kmscon/kmscon.conf`. Set the palette there with the same keys as on
NixOS:

```ini
palette=custom
palette-light-red=191,97,106
```

kmscon releases after 10.1.2 read `/etc/kmscon/kmscon.toml` instead, with the
colours as `#rrggbb` in a `[palette]` table:

```toml
[palette]
name = "custom"
light-red = "#bf616a"
```

#### Other terminals

Run by hand in a terminal emulator, bootvine draws with the emulator's colour
scheme; change it in the emulator's settings.

## Timing

| Key | Meaning |
| --- | --- |
| `keep-finished-units-for` | How long a finished unit stays in the tree, faded, before it leaves. |
| `hide-runs-shorter-than` | Runs shorter than this get no timer and no timeline bar. |
| `keep-final-frame-for` | How long the last frame stays before the console is handed back. |
| `wait-for-display-manager` | When a display manager is starting, how long to wait for it to switch to its own terminal instead, so the console's status lines never show in between. |

## Console font

bootvine draws with whatever font its terminal has, in one of two ways.

**On the virtual terminal**, the default, the kernel draws bootvine's text
with the console's bitmap font. bootvine reads which characters that font
covers and draws with the richest of four glyph sets the font covers
completely: Nerd Font, Unicode, code page and ASCII. It never mixes symbols
from two sets, so a font misses no glyph on the screen. The kernel's default
8x16 font, Terminus `ter-u32n` and `Lat2-Terminus16` all get the code page
set: `■` and `·` stage marks, `+` and `x` for done and failed, square bars
and `├─ └─` tree lines. A font with 512 glyphs takes the bit that selects the
bright colours, so bootvine then uses only 8 colours. Pick a font with 256
glyphs, in a size that suits the screen, such as Terminus `ter-u32n` on a
high-resolution screen.

**Under kmscon**, an optional terminal, bootvine draws with an anti-aliased
TrueType font and, with a Nerd Font, icons. It is off by default;
[Richer look with kmscon](kmscon.md) explains what changes, what it costs and
how to set it up.

With a font that has them, bootvine also draws tree lines with rounded
corners (`├─ ╰─ │`),
bare state icons instead of `[ ]` brackets, progress bars (`━━━╸`), rounded
panel titles and a `∑` summary footer, in the style of
[nix-output-monitor](https://github.com/maralorn/nix-output-monitor). Console
bitmap fonts lack those glyphs and keep the plain look.

## Early kernel messages

bootvine silences the kernel console while it runs, but kernel messages from
before it starts still reach the screen. To keep those to errors, lower the
console log level: the install page of your system shows how.

The same holds for systemd's status lines: from the start of the initrd until
bootvine runs, systemd prints a line for every unit. With
`systemd.show_status=auto` on the kernel command line, systemd prints only
failed and slow units before bootvine takes over. `quiet` implies it, and the
NixOS module sets it.

## Running it by hand

The units run bootvine with its defaults. Run by hand, it takes these options:

| Option | Meaning |
| --- | --- |
| `--config <path>` | Read the settings from another file than `/etc/bootvine.toml`. |
| `--hold <duration>` | Override `timing.keep-final-frame-for`, e.g. `3s`. |
| `--target <unit>` | Root the tree at this unit instead of the default target. |
| `--user` | Watch your user service manager instead of PID 1. |
| `--shutdown` | Follow a shutdown instead of a boot. |

[Development](development.md#tests) shows how to watch your user manager
start a set of sample units this way.
