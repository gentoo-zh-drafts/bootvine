{ machine, ... }:
{
  name = "bootvine-kmscon-console";

  enableOCR = true;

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
        sample-database = "stop";
      };
    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ../shared/screen_recording.py
    + builtins.readFile ./check.py;
}
