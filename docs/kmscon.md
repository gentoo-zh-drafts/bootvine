# Richer look with kmscon

By default bootvine draws on the kernel's virtual terminal with the console's
bitmap font: 16 colours, square tree lines and bracketed marks such as `[ ]`
and a `| / - \` spinner. That is what you get after installing it, and what
the [README](../README.md) and the [guide](guide.md) show first.

[kmscon](https://github.com/kmscon/kmscon) is an optional terminal that draws
on the screen with an anti-aliased TrueType font. bootvine can run inside it,
in the initrd, in stage 2 and at shutdown, and then shows a richer look. You
have to turn it on and pick a font yourself.

## What changes

The terminal and its font decide which of three looks bootvine has:

| Terminal and font | Look | Recordings |
| --- | --- | --- |
| Virtual terminal, bitmap font such as Terminus (the default) | 16 colours, or 8 with a 512-glyph font, square tree lines, `[ ]` marks, a `\| / - \` spinner | [boot](https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/boot.gif), [greetd-login](https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/greetd-login.webp), [failing-units](https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/failing-units.webp) |
| kmscon, TrueType font without Nerd Font glyphs | a truecolor [Nord](https://www.nordtheme.com) theme with rounded tree lines, round stage marks and progress bars; a `\| / - \` spinner | [kmscon-luks-volume](https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/kmscon-luks-volume.webp) |
| kmscon, the "Mono" variant of a [Nerd Font](https://www.nerdfonts.com) | the same, with icons, a round spinner and powerline segments | [kmscon-getty-login](https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/kmscon-getty-login.webp), and the scripted [boot](https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/nerd-font-boot.gif) and [shutdown](https://codeberg.org/wvhulle/bootvine/raw/branch/recordings/nerd-font-shutdown.gif) |

bootvine asks fontconfig which characters the font named in
`BOOTVINE_TERMINAL_FONT` and its fallbacks cover, and draws with the richest
glyph set the font covers completely: Nerd Font, Unicode, code page or ASCII.
With a Nerd Font it draws its check, cross, play and stage marks
with the font's icons, puts an icon before the host, system, generation and
kernel in the header, before the running and waiting counts, before unit kinds
such as sockets and mounts, and in the password prompt, spins a Nerd Font
spinner for running units, and divides text with a powerline chevron. The
[guide](guide.md#marks-per-font) lists each mark per font.

## Before you switch

- kmscon and its libraries (pango, cairo, Mesa's GBM) add tens of megabytes to
  the initramfs.
- bootvine no longer switches terminals or repaints after other programs
  write to `tty12`; kmscon brings `tty12` forward and covers the kernel's
  text. bootvine shows passphrase prompts itself, and stops systemd's console
  password agent while it runs, since the agent would read the same keys
  behind kmscon. bootvine starts it again when it exits.
- kmscon reads the keyboard through evdev and xkbcommon, so the initramfs
  needs the `evdev` module, and kmscon needs the xkb layout passed with
  `--xkb-layout`. It ignores the kernel keymap that `console.keyMap` or
  `loadkeys` sets, so without the right xkb layout a passphrase is typed in
  the US layout.
- A bootvine built without its `fontconfig` feature, such as the static
  build, cannot read the font's coverage and draws the Unicode glyph set,
  without Nerd Font icons.

## Pick a font

For the full look, pick the "Mono" variant of a Nerd Font; the other variants
draw icons wider than one cell. Some popular ones:

| Family name | nixpkgs | Arch Linux |
| --- | --- | --- |
| `JetBrainsMono Nerd Font Mono` | `nerd-fonts.jetbrains-mono` | `ttf-jetbrains-mono-nerd` |
| `FiraCode Nerd Font Mono` | `nerd-fonts.fira-code` | `ttf-firacode-nerd` |
| `Hack Nerd Font Mono` | `nerd-fonts.hack` | `ttf-hack-nerd` |
| `DejaVuSansM Nerd Font Mono` | `nerd-fonts.dejavu-sans-mono` | `ttf-dejavu-nerd` |

Name the Nerd Font family, not the font it was patched from: `JetBrains Mono`
is the original font without icons, even when the Nerd Font is installed next
to it. `fc-list : family | grep 'Nerd Font Mono'` lists the families you have.

kmscon picks the font size from the screen resolution unless you set one.

## On NixOS

bootvine follows NixOS's own `services.kmscon` options into the initrd,
stage 2 and shutdown, so you configure kmscon in one place.

1. Turn it on, in one of two ways:

   - **kmscon everywhere**: kmscon also replaces the text logins on the
     virtual terminals, and bootvine follows it without further options.

     ```nix
     services.kmscon.enable = true;
     ```

   - **kmscon only for bootvine**: the text logins stay on the kernel's
     terminals.

     ```nix
     services.bootvine.kmscon.enable = true;
     ```

2. Add the font to `fonts.packages` and name its family:

   ```nix
   fonts.packages = [ pkgs.nerd-fonts.jetbrains-mono ];
   services.kmscon.config.font-name = "JetBrainsMono Nerd Font Mono";
   ```

   Only the regular and bold files of that family go into the initrd, a few
   megabytes even for a Nerd Font package of hundreds of megabytes. A font in
   home-manager's `home.packages` is not seen. The build fails when
   `font-name` names no family in `fonts.packages`, and prints a warning when
   the font has no Nerd Font glyphs; `nixos-rebuild` only shows that warning
   with `-L`, or later with `nix log`. Without `font-name`, kmscon uses
   fontconfig's `monospace`. Other kmscon settings in
   `services.kmscon.config`, such as `font-size` or `palette`, apply to
   bootvine too; `hwaccel` and `libseat` are left off in the initrd.

3. Set your keyboard layout if it is not US, so a disk passphrase is not typed
   in the US layout:

   ```nix
   services.xserver.xkb.layout = "be";
   services.kmscon.useXkbConfig = true;
   ```

   Or set `services.kmscon.config.xkb-layout` directly.

4. If kmscon comes from git after 10.1.2, with the rewritten configuration in
   `kmscon.toml`, tell the module so:

   ```nix
   services.bootvine.kmscon.configFormat = "toml";
   ```

   That kmscon ignores `--configdir` and `--no-reset-env`, still reports
   version 10.1.2, and resets the environment bootvine reads its font from,
   so bootvine draws Nerd Font glyphs the font may lack. With `toml` the
   module writes a `kmscon.toml` instead, translating `font-name`,
   `font-size`, `font-engine`, `palette`, `hwaccel`, `drm` and the `xkb-*`
   keys, and warns about the other keys in `services.kmscon.config`. Releases
   after 10.1.2 get `toml` by default.

The module adds what kmscon needs in the initrd by itself: kmscon and its
libraries, the `evdev` module for the keyboard, the two font files, xkb's
layouts and fontconfig. It sets `COLORTERM=truecolor` so bootvine draws with its
base16 theme; `services.bootvine.theme` picks another one, as
[Themes](configuration.md#themes) describes.

## On other distributions

The drop-ins in `bootvine-systemd/system-files/systemd/kmscon/` run bootvine inside
kmscon in stage 2 once copied to `/etc/systemd/system/`. They use fontconfig's
`monospace`; to name a font, override `BOOTVINE_TERMINAL_FONT` in another
drop-in:

```ini
[Service]
Environment=BOOTVINE_TERMINAL_FONT="JetBrainsMono Nerd Font Mono"
```

bootvine does not yet add kmscon to a dracut or mkinitcpio initramfs, so the
initrd part of the boot keeps the default look.

## Check

After a reboot, see which glyphs and palette bootvine picked:

```sh
journalctl -b -t bootvine -o verbose --grep picked | grep -E 'MESSAGE|PALETTE|TIER'
```

`PALETTE=TrueColorTerminal` means the truecolor theme, and `TIER=NerdFont`
means the font has every Nerd Font glyph bootvine draws. `TIER=Unicode` means
it lacks some of them and bootvine draws without icons; check that
`font-name` names the Nerd Font family.
