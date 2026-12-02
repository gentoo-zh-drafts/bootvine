{ machine, ... }:
{
  name = "bootvine-console-interference";

  nodes.machine = {
    imports = [
      machine
      ../shared/held-boot.nix
      ./held-units.nix
    ];
  };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ../shared/held_boot.py
    + builtins.readFile ./check.py;
}
