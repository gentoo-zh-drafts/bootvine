{
  bootvineCheck.unitHolds.finishing-during-restart = "start";

  systemd.services = {
    failing-after-restart = {
      description = "Unit failing after a restart of the manager";
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "/bin/sh -c 'echo no carrier on uplink; exit 3'";
      };
    };
    finishing-during-restart = {
      description = "Unit finishing around a restart of the manager";
      serviceConfig.Type = "oneshot";
    };
  };
}
