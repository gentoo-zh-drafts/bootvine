{ lib, ... }:
{
  imports = [
    ../../features/initrd-shell.nix
    ../../features/secret-disk-drive.nix
  ];
  boot.initrd.systemd.services.panic-on-fail.wantedBy = lib.mkForce [ ];
}
