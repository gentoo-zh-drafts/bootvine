{ config, ... }:
{
  imports = [
    ../../features/initrd-shell.nix
    ../../features/secret-disk-drive.nix
    ../../features/held-boot.nix
  ];

  bootvineCheck.unitHolds.initrd-switch-hold = "initrd-start";

  boot.initrd.systemd = {
    extraBin.systemd-ask-password = "${config.boot.initrd.systemd.package}/bin/systemd-ask-password";
    services = {
      initrd-switch-hold = {
        description = "Root switch held for the check";
        wantedBy = [ "initrd.target" ];
        before = [ "initrd.target" ];
        unitConfig.DefaultDependencies = false;
        serviceConfig.Type = "oneshot";
      };
      unanswered-prompt = {
        description = "Prompt left open over the root switch";
        unitConfig.DefaultDependencies = false;
        serviceConfig = {
          Type = "simple";
          ExecStart = "/bin/systemd-ask-password --no-tty --timeout=0 'Unanswered passphrase'";
        };
      };
    };
  };
}
