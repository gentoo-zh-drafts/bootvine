{ lib, ... }:
{
  imports = [
    ../../features/initrd-shell.nix
    ../../features/session-terminal-holder.nix
  ];

  bootvineCheck.unitHolds = {
    initrd-hardware-probe = "initrd-start";
    sample-database = "stop";
  };
  boot = {
    kernelParams = lib.mkAfter [ "console=tty0" ];
    initrd.systemd.settings.Manager.ShowStatus = lib.mkForce true;
  };
  systemd.settings.Manager.ShowStatus = lib.mkForce true;
}
