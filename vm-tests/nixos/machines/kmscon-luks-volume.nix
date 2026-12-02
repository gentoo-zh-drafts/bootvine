{ lib, pkgs, ... }:
{
  imports = [ ./luks-volume.nix ];

  services.bootvine = {
    kmscon.enable = true;
    settings = lib.mkForce { };
  };

  services.kmscon = {
    useXkbConfig = true;
    config.font-name = "Lilex";
  };

  services.xserver.xkb.layout = "fr";

  fonts.packages = [ pkgs.lilex ];

  console.font = lib.mkForce null;
}
