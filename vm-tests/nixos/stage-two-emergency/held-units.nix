{
  systemd.services = {
    backdoor.unitConfig = {
      DefaultDependencies = false;
      IgnoreOnIsolate = true;
    };
    essential-mount-check = {
      description = "Essential mount check";
      onFailure = [ "emergency.target" ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "/bin/sh -c 'echo superblock is corrupt; exit 32'";
      };
    };
  };
}
