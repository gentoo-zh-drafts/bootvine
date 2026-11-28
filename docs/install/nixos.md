# NixOS

The NixOS module installs bootvine, enables its units and adds it to the
systemd initrd.

## Install

1. Add the flake to your system flake's inputs and pass its module in:

   ```nix
   {
     inputs.bootvine = {
       url = "git+https://codeberg.org/wvhulle/bootvine";
       inputs.nixpkgs.follows = "nixpkgs";
     };

     outputs = { nixpkgs, bootvine, ... }: {
       nixosConfigurations.my-host = nixpkgs.lib.nixosSystem {
         modules = [
           bootvine.nixosModules.default
           ./configuration.nix
         ];
       };
     };
   }
   ```

2. Enable it in `configuration.nix`:

   ```nix
   {
     services.bootvine.enable = true;
   }
   ```

   The initrd is a systemd initrd by default since NixOS 26.05. On NixOS
   25.11 and earlier, also set `boot.initrd.systemd.enable = true` to show the
   boot from the initrd.

3. Rebuild and reboot:

   ```sh
   sudo nixos-rebuild switch --flake .#my-host
   ```

The flake builds bootvine with [crane](https://github.com/ipetkov/crane), so a
rebuild reuses the compiled dependencies; they are also in the `wvhulle`
[Cachix](https://www.cachix.org) cache the flake offers.

### Without flakes

Import the module from a tarball, or from a source pinned with
[npins](https://github.com/andir/npins) or [niv](https://github.com/nmattia/niv).
It builds bootvine with your system's nixpkgs:

```nix
{
  imports = [
    "${fetchTarball "https://codeberg.org/wvhulle/bootvine/archive/main.tar.gz"}/nix/nixos-module.nix"
  ];

  services.bootvine.enable = true;
}
```

Then run `sudo nixos-rebuild switch`. The repository's `default.nix` also
exposes `bootvine`, `overlay` and `nixosModule`.

## Configure

Set only the keys you want to change under `services.bootvine.settings`; the
[Configuration](../configuration.md) page lists them. The module writes them to
`/etc/bootvine.toml` in the real root and the initrd, and the rebuild fails if
`bootvine check` rejects them:

```nix
services.bootvine.settings = {
  colors.tree.running-marker = "light-yellow";
  timing.keep-final-frame-for = "500ms";
};
```

`bootvine defaults --format nix` prints every key with its default, ready to
paste.

To change how the 16 console colours look, set `console.colors`. To keep the
kernel messages from before bootvine starts to errors, set:

```nix
boot.consoleLogLevel = 3;
```

To set the console font, see [Console font](../configuration.md#console-font):

```nix
console = {
  earlySetup = true;
  font = "ter-u32n";
  packages = [ pkgs.terminus_font ];
};
```

### kmscon

[kmscon](../configuration.md#console-font) draws bootvine in an anti-aliased
TrueType font with truecolor, so bootvine shows its
[rich look](../configuration.md#colours): a Tokyo Night theme, rounded tree
lines and, with a Nerd Font, icons. bootvine follows NixOS's own
`services.kmscon` options into the initrd, stage 2 and shutdown, so you
configure kmscon in one place.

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

2. Pick a monospace font from `fonts.packages`. A Nerd Font's "Mono" variant
   gives bootvine its icons:

   ```nix
   fonts.packages = [ pkgs.nerd-fonts.jetbrains-mono ];
   services.kmscon.config.font-name = "JetBrainsMono Nerd Font Mono";
   ```

   Only the regular and bold files of that family go into the initrd, a few
   megabytes even for a Nerd Font package of hundreds of megabytes. The build
   fails when `font-name` names no family in `fonts.packages`. Without
   `font-name`, kmscon uses fontconfig's `monospace`. Other kmscon settings in
   `services.kmscon.config`, such as `font-size` or `palette`, apply to
   bootvine too; `hwaccel` and `libseat` are left off in the initrd.

3. Set your keyboard layout if it is not US. kmscon reads the keyboard with
   xkb and ignores `console.keyMap`, so without this a disk passphrase is
   typed in the US layout:

   ```nix
   services.xserver.xkb.layout = "be";
   services.kmscon.useXkbConfig = true;
   ```

   Or set `services.kmscon.config.xkb-layout` directly.

The module adds what kmscon needs in the initrd by itself: kmscon and its
libraries, the `evdev` module for the keyboard, the two font files, xkb's
layouts and fontconfig. While bootvine runs under kmscon it answers passphrase
prompts itself, and it pauses systemd's console password agent, which would
otherwise read the same keys from behind kmscon. It sets `COLORTERM=truecolor`
so bootvine picks the truecolor theme; a `[colors]` table in
`services.bootvine.settings` replaces that theme.

Check after a reboot which glyphs and palette bootvine picked:

```sh
journalctl -b -t bootvine -o verbose --grep picked | grep -E 'MESSAGE|PALETTE|ICONS|SEPARATOR'
```

`PALETTE=TrueColorTerminal` means the truecolor theme, and `ICONS=Covered`
means the font has the Nerd Font icons.

## Check

After a reboot:

```sh
sudo bootvine health
```

## Upgrade

Update the flake input (`nix flake update bootvine`) or the pinned source, then
rebuild and reboot; the rebuild also rebuilds the initrd.

## Uninstall

Remove `services.bootvine.enable` and the module import, then rebuild.
