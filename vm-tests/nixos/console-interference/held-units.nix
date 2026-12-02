{
  systemd.services.short-probe = {
    description = "Short probe";
    serviceConfig = {
      Type = "oneshot";
      ExecStart = "/bin/sh -c 'sleep 0.2'";
    };
  };
}
