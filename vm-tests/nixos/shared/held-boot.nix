{ lib, ... }:
{
  systemd = {
    settings.Manager.ShowStatus = lib.mkForce true;
    services.boot-hold = {
      description = "Boot held for the check";
      wantedBy = [ "multi-user.target" ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "/bin/sh -c 'until [ -e /run/release-boot-hold ]; do sleep 0.1; done'";
      };
    };
  };
}
