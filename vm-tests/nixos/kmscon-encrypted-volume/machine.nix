{ lib, pkgs, ... }:
{
  imports = [ ../encrypted-volume/machine.nix ];

  services.bootvine.kmscon = {
    enable = true;
    font = {
      package = pkgs.lilex;
      name = "Lilex";
    };
  };

  console.font = lib.mkForce null;
}
