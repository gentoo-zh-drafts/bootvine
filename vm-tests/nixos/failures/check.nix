{ machine, ... }:
{
  name = "bootvine-failures";

  nodes.machine =
    { ... }:
    {
      imports = [
        machine
        ../shared/recorded-display.nix
        ../shared/unit-holds.nix
      ];
      bootvineSample.startFailuresByHand = true;
      testing.initrdBackdoor = true;
      bootvineCheck.unitHolds = {
        initrd-failures-hold = "initrd-start";
        boot-failures-hold = "start";
      };

      boot.initrd.systemd = {
        services.initrd-failures-hold = {
          description = "Initrd held for the check";
          wantedBy = [ "initrd.target" ];
          before = [ "initrd.target" ];
          unitConfig.DefaultDependencies = false;
          serviceConfig.Type = "oneshot";
        };
      };

      systemd.services.boot-failures-hold = {
        description = "Boot held for the check";
        wantedBy = [ "multi-user.target" ];
        serviceConfig.Type = "oneshot";
      };

    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ../shared/screen_recording.py
    + builtins.readFile ./check.py;
}
