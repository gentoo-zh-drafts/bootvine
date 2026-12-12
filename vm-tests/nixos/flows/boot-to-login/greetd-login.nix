{ lib, ... }:
{
  imports = [ ../../features/initrd-shell.nix ];

  bootvineCheck.unitHolds = {
    initrd-hardware-probe = "initrd-start";
    late-sensor-probe = "start";
    sample-database = "stop";
  };
  boot.kernelParams = lib.mkAfter [
    "systemd.show_status=yes"
    "console=tty0"
  ];
  systemd = {
    settings.Manager.ShowStatus = lib.mkForce true;
    services.late-sensor-probe = {
      wantedBy = [ "graphical.target" ];
      after = [ "greetd.service" ];
      serviceConfig.Type = "oneshot";
    };
  };
}
