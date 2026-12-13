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
origin = "emphasis"
separators = "dim"
total-time = "emphasis"
segment-text = "background"
host-background = "info"
system-background = "highlight"
generation-background = "accent"
kernel-background = "done"

[colors.stages]
branches = "dim"
finished-label = "muted"
finished-time = "done"
unit-count = "muted"
failed-count = "failed"
current = "highlight"

[colors.tree]
branches = "dim"
columns = "dim"
target = "accent"
current-stage = "highlight"
reached-stage = "done"
running-unit = "emphasis"
running-marker = "running"
waiting-unit = "muted"
waiting-marker = "waiting"
finished-unit = "dim"
finished-marker = "done"
failed-unit = "failed"
overflow = "muted"

[colors.timeline]
rule = "line"
title = "info"
axis = "dim"
milestone = "accent"
finished = "done"
finished-label = "muted"
failed = "failed"
queued-bar = "muted"
running = "running"
running-label = "emphasis"

[colors.failures]
rule = "line"
title = "failed"
unit = "failed"
reason = "emphasis"
log = "muted"
overflow = "dim"

[colors.footer]
rule = "line"
done = "done"
running = "running"
waiting = "waiting"
failed = "failed"
no-failures = "muted"

[colors.password]
frame = "highlight"
message = "emphasis"
hint = "dim"
checking = "muted"
backdrop = "line"

[palette]
background = "base00"
emphasis = "base05"
muted = "base04"
dim = "base03"
line = "base02"
running = "base09"
done = "base0B"
failed = "base08"
waiting = "base0D"
info = "base0D"
accent = "base0C"
highlight = "base0E"

[console-palette]
background = "black"
emphasis = "white"
muted = "gray"
dim = "dark-gray"
line = "dark-gray"
running = "yellow"
done = "green"
failed = "light-red"
waiting = "gray"
info = "gray"
accent = "cyan"
highlight = "yellow"

[theme]
scheme-directory = "/usr/share/themes"
base00 = "#2E3440"
base01 = "#3B4252"
base02 = "#434C5E"
base03 = "#4C566A"
base04 = "#D8DEE9"
base05 = "#E5E9F0"
base06 = "#ECEFF4"
base07 = "#8FBCBB"
base08 = "#BF616A"
base09 = "#D08770"
base0A = "#EBCB8B"
base0B = "#A3BE8C"
base0C = "#88C0D0"
base0D = "#81A1C1"
base0E = "#B48EAD"
base0F = "#5E81AC"

[timing]
keep-finished-units-for = "2s"
hide-runs-shorter-than = "1s"
keep-final-frame-for = "1s"
wait-for-display-manager = "10s"
```

## Colours

Colours are set in four layers. Each layer names what the next one fills in:

| Table | Maps | Used on |
| --- | --- | --- |
| `[colors.*]` | a part of the screen to a semantic colour name | every terminal |
| `[palette]` | a semantic name to a base16 slot | truecolor terminals |
| `[console-palette]` | a semantic name to one of the 16 console colours | the virtual terminal and other terminals |
| `[theme]` | the base16 slots `base00` to `base0F` to `#rrggbb` | truecolor terminals |

To change the whole look, change the `[theme]`. To recolour one meaning
everywhere, such as everything that is running, change one key in `[palette]`
or `[console-palette]`. To recolour one part of the screen, change one key in
`[colors.*]`.

On a terminal that sets `COLORTERM` to `truecolor` or `24bit`, as
[kmscon](kmscon.md) does under the NixOS module, bootvine draws with the
`[theme]` through `[palette]`; everywhere else it draws with
`[console-palette]`. How those 16 console colours look is the console palette,
set per system as described on its install page. The header's
`*-background` keys draw its parts as powerline segments only on a truecolor
terminal.

### Semantic names

| Name | `[palette]` default | `[console-palette]` default | Meaning |
| --- | --- | --- | --- |
| `background` | `base00` | `black` | text on coloured header segments |
| `emphasis` | `base05` | `white` | running units, reasons, the origin |
| `muted` | `base04` | `gray` | waiting units, labels, journal lines |
| `dim` | `base03` | `dark-gray` | tree lines, finished units, hints |
| `line` | `base02` | `dark-gray` | rules and the popup backdrop |
| `running` | `base09` | `yellow` | running markers, bars and tallies |
| `done` | `base0B` | `green` | finished markers, bars and tallies |
| `failed` | `base08` | `light-red` | failed units and tallies |
| `waiting` | `base0D` | `gray` | waiting markers and tallies |
| `info` | `base0D` | `gray` | the timeline title, the host segment |
| `accent` | `base0C` | `cyan` | the target, milestones |
| `highlight` | `base0E` | `yellow` | the current stage, the passphrase popup |

`[colors.*]` values are these names. `[console-palette]` values are the 16
console colour names, such as `yellow`, `light-yellow`, `gray` and
`dark-gray`, or `#rrggbb`. Each `[colors.*]` table covers one part of the
screen:

| Table | Part |
| --- | --- |
| `header` | the top line with the origin and total time |
| `stages` | the finished stages, such as the initrd |
| `tree` | the unit tree |
| `timeline` | the timeline of the slowest units |
| `failures` | the failed units with their reason and last journal lines |
| `footer` | the tallies of done, running, waiting and failed units |
| `password` | the passphrase popup |

### Themes

`[theme]` takes a [base16](https://github.com/tinted-theming/home) scheme.
The built-in one is [Nord](https://www.nordtheme.com).
Name one of the schemes from
[tinted-theming](https://github.com/tinted-theming/schemes) to use it instead,
and set single slots to change them; a slot set here takes precedence over the
named scheme's:

```toml
[theme]
name = "catppuccin-mocha"
base09 = "#f9e2af"
```

bootvine reads `<scheme-directory>/<name>.yaml` when it starts. The
`scheme-directory` defaults to `/usr/share/themes`, where the base16 scheme
packages of distributions put them, such as `base16-schemes` in nixpkgs. To
install the schemes by hand:

```sh
git clone https://github.com/tinted-theming/schemes
sudo install -D -m 644 -t /usr/share/themes schemes/base16/*.yaml
```

The initramfs hooks copy the named scheme next to `/etc/bootvine.toml`;
`bootvine theme-file` prints which file that is. `bootvine check` fails when
the config or the scheme is missing or invalid, and so does bootvine at boot:
it stops with the same error instead of drawing with a config it could not
read. Only a missing `/etc/bootvine.toml` means the defaults. Scheme files
follow the current
tinted-theming format, with the colours under a `palette:` map. Without a
name, the slots set in
`[theme]` change the built-in Nord. The `[theme]` that
`bootvine defaults` prints lists all sixteen slots of Nord, so leave
them out when you name a scheme, or they take precedence over it.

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
TrueType font, truecolor and, with a Nerd Font, icons. It is off by default;
[Richer look with kmscon](kmscon.md) explains what changes, what it costs and
how to set it up.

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
