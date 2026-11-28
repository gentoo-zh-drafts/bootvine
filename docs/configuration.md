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
origin = "white"
separators = "dark-gray"
total-time = "white"
segment-text = "reset"
host-background = "reset"
system-background = "reset"
generation-background = "reset"
kernel-background = "reset"

[colors.stages]
branches = "dark-gray"
finished-label = "gray"
finished-time = "green"
unit-count = "gray"
failed-count = "light-red"
current = "white"

[colors.tree]
branches = "dark-gray"
columns = "dark-gray"
target = "cyan"
current-stage = "yellow"
reached-stage = "green"
running-unit = "white"
running-marker = "yellow"
waiting-unit = "gray"
waiting-marker = "gray"
finished-unit = "dark-gray"
finished-marker = "green"
failed-unit = "light-red"
overflow = "gray"

[colors.timeline]
rule = "dark-gray"
title = "gray"
axis = "dark-gray"
milestone = "green"
finished = "green"
finished-label = "gray"
failed = "light-red"
queued-bar = "gray"
running = "yellow"
running-label = "white"

[colors.failures]
rule = "dark-gray"
title = "light-red"
unit = "light-red"
reason = "white"
log = "gray"
overflow = "dark-gray"

[colors.footer]
rule = "dark-gray"
done = "green"
running = "yellow"
waiting = "gray"
failed = "light-red"
no-failures = "gray"

[colors.password]
frame = "yellow"
message = "white"
hint = "dark-gray"
checking = "gray"
rejected = "light-red"
backdrop = "dark-gray"

[timing]
keep-finished-units-for = "2s"
hide-runs-shorter-than = "1s"
keep-final-frame-for = "1s"
wait-for-display-manager = "10s"
```

## Colours

Each `[colors.*]` table covers one part of the screen:

| Table | Part |
| --- | --- |
| `header` | the top line with the origin and total time |
| `stages` | the finished stages, such as the initrd |
| `tree` | the unit tree |
| `timeline` | the timeline of the slowest units |
| `failures` | the failed units with their reason and last journal lines |
| `footer` | the tallies of done, running, waiting and failed units |
| `password` | the passphrase popup |

Values are the 16 console colour names, such as `yellow`, `light-yellow`,
`gray` and `dark-gray`, or `#rrggbb`. How those 16 colours look is the console
palette, set per system as described on its install page.

Without a `[colors]` table, bootvine picks the colours itself. On the virtual
terminal it uses the defaults above. On a terminal that sets `COLORTERM` to
`truecolor` or `24bit`, as kmscon does under the NixOS module, it uses a
[Tokyo Night](https://github.com/folke/tokyonight.nvim) theme: orange for
running units, green for done, blue for waiting, red for failures, and a
powerline header in coloured segments. A `[colors]` table replaces the whole
theme, with the defaults above for the keys it leaves out. The header's
`*-background` keys draw its parts as segments; they are `reset`, which turns
segments off, on the virtual terminal.

With a font that has them, bootvine also draws tree lines with rounded
corners (`├─ ╰─ │`),
bare state icons instead of `[ ]` brackets, progress bars (`━━━╸`), rounded
panel titles and a `∑` summary footer, in the style of
[nix-output-monitor](https://github.com/maralorn/nix-output-monitor). Console
bitmap fonts lack those glyphs and keep the plain look.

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
covers and uses plain fallbacks for the ones it is missing, for example `x`
instead of `×`. A font with 512 glyphs takes the bit that selects the bright
colours, so bootvine then uses only 8 colours. Pick a font with 256 glyphs, in
a size that suits the screen, such as Terminus `ter-u32n` on a high-resolution
screen:

| Font | Falls back for |
| --- | --- |
| kernel default (8x16) | `×`, `…`, the stage marks, eighth-step bars |
| `ter-u32n` | `×`, `…`, eighth-step bars |
| `ter-132n` | `√`, the stage marks, the growing bar tip |

**Under [kmscon](https://github.com/kmscon/kmscon)**, bootvine runs in a
terminal that kmscon draws on `tty12` with an anti-aliased TrueType font, and
kmscon picks the font size from the screen resolution. bootvine asks
fontconfig which characters the font in `BOOTVINE_TERMINAL_FONT` and its
fallbacks cover, and uses plain fallbacks for the rest, as on the virtual
terminal. With a [Nerd Font](https://www.nerdfonts.com), bootvine draws its
check, cross, play and stage marks with the font's icons, puts an icon before
the host, system, generation and kernel in the header, before the running and
waiting counts, before unit kinds such as sockets and mounts, and in the
password prompt, spins a Nerd Font spinner for running units, and divides text
with a powerline chevron. Other fonts divide it with `│`, or `|` in plain
ASCII. Pick the "Mono" variant of a Nerd Font, since the others draw icons
wider than one cell.

Before you switch, weigh these costs:

- kmscon and its libraries (pango, cairo, Mesa's GBM) add tens of megabytes to
  the initramfs;
- bootvine no longer switches terminals or repaints after other programs
  write to `tty12`; kmscon brings `tty12` forward and covers the kernel's
  text. bootvine shows passphrase prompts itself, and stops systemd's console
  password agent while it runs, since the agent would read the same keys
  behind kmscon. bootvine starts it again when it exits;
- kmscon reads the keyboard through evdev and xkbcommon, so the initramfs
  needs the `evdev` module, and kmscon needs the xkb layout passed with
  `--xkb-layout`. It ignores the kernel keymap that `console.keyMap` or
  `loadkeys` sets, so without the right xkb layout a passphrase is typed in
  the US layout;
- a bootvine built without its `fontconfig` feature, such as the static
  build, cannot read the font's coverage and assumes it has every glyph
  except Nerd Font icons.

On NixOS, bootvine follows [`services.kmscon`](install/nixos.md#kmscon).
Elsewhere, the drop-ins in `bootvine/system-files/systemd/kmscon/` run it in
stage 2 once copied to `/etc/systemd/system/`; bootvine does not yet add
kmscon to a dracut or mkinitcpio initramfs.

## Early kernel messages

bootvine silences the kernel console while it runs, but kernel messages from
before it starts still reach the screen. To keep those to errors, lower the
console log level: the install page of your system shows how.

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
