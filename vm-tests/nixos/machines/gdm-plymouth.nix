{ lib, pkgs, ... }:
{
  services = {
    displayManager.gdm.enable = true;
    desktopManager.gnome.enable = true;
    gnome.core-apps.enable = false;
  };

  boot = {
    plymouth.enable = true;
    kernelParams = [
      "quiet"
      "splash"
    ];
    initrd.systemd.services.bootvine.wantedBy = lib.mkForce [ ];
  };

  systemd.services.slow-graphical-boot = {
    description = "Slow graphical boot";
    wantedBy = [ "graphical.target" ];
    before = [ "graphical.target" ];
    after = [ "basic.target" ];
    serviceConfig = {
      Type = "oneshot";
      ExecStart = "${pkgs.coreutils}/bin/sleep 25";
    };
  };

  virtualisation.vmVariant.virtualisation = {
    memorySize = lib.mkForce 4096;
    cores = lib.mkForce 4;
  };
}
