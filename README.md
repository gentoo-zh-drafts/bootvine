# bootvine

A live tree of service manager jobs on the console, for
[systemd](https://systemd.io) and [OpenRC](https://github.com/OpenRC/openrc),
in the spirit of
[nix-output-monitor](https://github.com/maralorn/nix-output-monitor). It
replaces the vertically scrolling kernel and service lines with the units still pending. In the room the tree leaves a timeline is displayed of the slowest ones that ran.

_I made bootvine out of frustration with the boot screen of most Linux distributions._

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/boot-on-vt.gif" width="691" alt="A boot through the initrd into stage 2, with one failed unit, in the kernel console's look">

_What bootvine looks like out of the box on the kernel console, replayed by the `boot-on-vt` example._

## What it does

- **Follows the boot** from the systemd initrd through stage 2, a
  **resume from hibernation** and the **shutdown**. Under OpenRC, it follows
  only the boot.
- **Answers passphrase prompts** such as a
  [LUKS](https://gitlab.com/cryptsetup/cryptsetup) unlock, in place over the
  tree.
- **Shows why a unit failed**, with its last journal lines.

The [guide](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/guide.md) walks through each part of the screen and lists
what each service manager covers.

## Richer look with kmscon

<img src="https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/boot-on-kmscon.gif" width="691" alt="The same boot with a Nerd Font: icons, a round spinner and powerline segments">

_The same boot in kmscon with a Nerd Font, replayed by the `boot-on-kmscon` example._

Optionally, bootvine runs inside [kmscon](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/kmscon.md), which draws with
an anti-aliased TrueType font. With a Nerd Font such as
`JetBrainsMono Nerd Font Mono` it adds icons, a round spinner and powerline
segments, as above. kmscon is off by default and adds tens of megabytes to the
initramfs; [Richer look with kmscon](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/kmscon.md) shows how to set it up.

## Requirements

- systemd ≥ 246 as PID 1, or [OpenRC](https://github.com/OpenRC/openrc)
  (built with `--no-default-features --features openrc`)
- a virtual terminal
- a systemd initrd, to show the boot from the initrd as well as stage 2

## Install

- [NixOS](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/install/nixos.md)
- [Arch Linux](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/install/arch-linux.md)
- [From source](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/install/from-source.md) on any systemd distribution
- [OpenRC](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/install/openrc.md)

## Try it without installing

With [Nix](https://nixos.org/download/), boot a sample [NixOS](https://nixos.org) machine with slow and
failing units in a [QEMU](https://www.qemu.org) window, without touching your
system's boot:

```sh
nix run git+https://codeberg.org/wvhulle/bootvine#sample-vm-greetd-login
```

It draws on the kernel console with a bitmap font, and logs in as root;
`poweroff` shows the shutdown.

Or play a scripted boot right in your terminal, with
[Rust](https://www.rust-lang.org/tools/install) installed:

```sh
git clone https://codeberg.org/wvhulle/bootvine.git
cd bootvine
cargo run --example boot-on-vt
```

Each scenario (`boot`, `shutdown`, `luks-unlock`) comes in two looks:
`-on-vt` for the kernel console and `-on-kmscon` for kmscon with a Nerd Font.
The [guide](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/guide.md#trying-it)
lists the other sample machines.

## Documentation

- [Guide](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/guide.md)
  to the screen: the tree, the timeline, failures, shutdown and passphrase
  prompts.
- [Packaging](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/packaging.md)
  bootvine for a distribution.
- [Configuration](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/configuration.md)
  of colours, timing and the console.
- [Richer look with kmscon](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/kmscon.md): a TrueType font and
  Nerd Font icons.
- [Architecture](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/architecture.md):
  how bootvine follows the boot and takes the console.
- [Development](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/development.md)
  and the [code style](https://codeberg.org/wvhulle/bootvine/src/branch/main/docs/style.md).

## License

[GPL-3.0-or-later](https://codeberg.org/wvhulle/bootvine/src/branch/main/LICENSE).
