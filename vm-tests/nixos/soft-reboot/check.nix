{ machine, ... }:
{
  name = "bootvine-soft-reboot";

  nodes.machine =
    { ... }:
    {
      imports = [
        machine
        ../shared/unit-holds.nix
      ];
      bootvineCheck.unitHolds.sample-database = "stop";
    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ../shared/held_boot.py
    + builtins.readFile ./check.py;
}
