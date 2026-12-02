{
  imports = [ ../../features/initrd-shell.nix ];

  bootvineCheck.unitHolds = {
    initrd-hardware-probe = "initrd-start";
    sample-database = "stop";
  };
}
