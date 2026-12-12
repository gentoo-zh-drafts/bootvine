{ lib, ... }:
{
  imports = [ ./unit-holds.nix ];

  bootvineCheck.unitHolds.boot-hold = "start";
  boot.kernelParams = lib.mkAfter [ "systemd.show_status=yes" ];

  systemd = {
    settings.Manager.ShowStatus = lib.mkForce true;
    services.boot-hold = {
      description = "Boot held for the check";
      wantedBy = [ "multi-user.target" ];
      serviceConfig.Type = "oneshot";
    };
  };
}
