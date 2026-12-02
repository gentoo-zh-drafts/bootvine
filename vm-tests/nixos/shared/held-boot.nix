{ lib, ... }:
{
  imports = [ ./unit-holds.nix ];

  bootvineCheck.unitHolds.boot-hold = "start";

  systemd = {
    settings.Manager.ShowStatus = lib.mkForce true;
    services.boot-hold = {
      description = "Boot held for the check";
      wantedBy = [ "multi-user.target" ];
      serviceConfig.Type = "oneshot";
    };
  };
}
