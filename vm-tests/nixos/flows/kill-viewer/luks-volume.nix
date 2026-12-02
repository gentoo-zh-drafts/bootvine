{ lib, ... }:
{
  imports = [
    ../../features/initrd-shell.nix
    ../../features/secret-disk-drive.nix
  ];
  boot.kernelParams = lib.mkAfter [
    "systemd.show_status=yes"
    "console=tty0"
  ];
}
