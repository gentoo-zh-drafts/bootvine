{ pkgs, ... }:
let
  secretDisk = import ../encrypted-volume/secret-disk.nix { inherit pkgs; };
in
{
  virtualisation.qemu.drives = [ secretDisk.qemuDrive ];
}
