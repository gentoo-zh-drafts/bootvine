{ lib, pkgs, ... }:
{
  imports = [ ../text-console/machine.nix ];

  services.bootvine.kmscon = {
    enable = true;
    font = {
      package = pkgs.nerd-fonts.jetbrains-mono;
      name = "JetBrainsMono Nerd Font Mono";
    };
  };

  console.font = lib.mkForce null;
}
