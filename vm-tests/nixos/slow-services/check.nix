{ machine, ... }:
{
  name = "bootvine-slow-services";

  nodes.machine =
    { lib, ... }:
    {
      imports = [
        machine
        ../shared/recorded-display.nix
        ../shared/unit-holds.nix
      ];
      testing.initrdBackdoor = true;
      bootvineCheck.unitHolds = {
        initrd-hardware-probe = "initrd-start";
        late-sensor-probe = "start";
        sample-database = "stop";
      };
      boot.kernelParams = lib.mkAfter [ "console=tty0" ];
      systemd = {
        settings.Manager.ShowStatus = lib.mkForce true;
        services.late-sensor-probe = {
          wantedBy = [ "graphical.target" ];
          after = [ "greetd.service" ];
          serviceConfig.Type = "oneshot";
        };
      };
    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ../shared/screen_recording.py
    + builtins.readFile ./check.py;
}
