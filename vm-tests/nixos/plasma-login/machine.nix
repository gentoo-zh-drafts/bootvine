{ lib, ... }:
{
  imports = [ ../text-console/machine.nix ];

  services = {
    displayManager.plasma-login-manager.enable = true;
    desktopManager.plasma6 = {
      enable = true;
      enableQt5Integration = false;
    };
    orca.enable = false;
    speechd.enable = false;
    fwupd.enable = false;
    geoclue2.enable = false;
    power-profiles-daemon.enable = false;
    pipewire.enable = false;
  };

  programs.kde-pim.enable = false;

  fonts.enableDefaultPackages = false;

  virtualisation.vmVariant.virtualisation = {
    memorySize = lib.mkForce 4096;
    cores = lib.mkForce 4;
  };
}
