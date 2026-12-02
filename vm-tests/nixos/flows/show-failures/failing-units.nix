{
  imports = [ ../../features/initrd-shell.nix ];

  bootvineSample.startFailuresByHand = true;
  bootvineCheck.unitHolds = {
    initrd-failures-hold = "initrd-start";
    boot-failures-hold = "start";
  };

  boot.initrd.systemd.services.initrd-failures-hold = {
    description = "Initrd held for the check";
    wantedBy = [ "initrd.target" ];
    before = [ "initrd.target" ];
    unitConfig.DefaultDependencies = false;
    serviceConfig.Type = "oneshot";
  };

  systemd.services.boot-failures-hold = {
    description = "Boot held for the check";
    wantedBy = [ "multi-user.target" ];
    serviceConfig.Type = "oneshot";
  };
}
