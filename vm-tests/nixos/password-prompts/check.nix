{ machine, ... }:
{
  name = "bootvine-password-prompts";

  nodes.machine = {
    imports = [
      machine
      ../shared/held-boot.nix
    ];
  };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ../shared/held_boot.py
    + builtins.readFile ./check.py;
}
