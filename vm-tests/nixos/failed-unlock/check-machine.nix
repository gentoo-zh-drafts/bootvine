{ lib, ... }:
{
  imports = [
    ../shared/initrd-shell.nix
    ../shared/secret-disk-drive.nix
  ];
  boot.initrd.systemd.services.panic-on-fail.wantedBy = lib.mkForce [ ];
}
