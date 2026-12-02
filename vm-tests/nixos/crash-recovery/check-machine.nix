{ lib, ... }:
{
  imports = [
    ../shared/initrd-shell.nix
    ../shared/secret-disk-drive.nix
  ];
  boot.kernelParams = lib.mkAfter [
    "systemd.show_status=yes"
    "console=tty0"
  ];
}
