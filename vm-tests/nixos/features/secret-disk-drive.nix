{ pkgs, ... }:
let
  secretDisk = import ./secret-disk.nix { inherit pkgs; };
in
{
  virtualisation.qemu.drives = [ secretDisk.qemuDrive ];
}
