{ lib, pkgs, ... }:
{
  imports = [ ../text-console/machine.nix ];

  services.bootvine = {
    kmscon.enable = true;
    settings = lib.mkForce { };
  };

  services.kmscon.config.font-name = "JetBrainsMono Nerd Font Mono";

  fonts.packages = [ pkgs.nerd-fonts.jetbrains-mono ];

  console.font = lib.mkForce null;
}
