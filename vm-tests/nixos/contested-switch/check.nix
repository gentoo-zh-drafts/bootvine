{ machine, pkgs }:
{
  name = "bootvine-contested-switch";

  nodes.machine =
    { lib, ... }:
    {
      imports = [
        machine
        ../shared/unit-holds.nix
      ];
      bootvineCheck.unitHolds.sample-database = "stop";
      systemd.services = {
        session-terminal-holder = {
          serviceConfig.ExecStart = "${lib.getExe pkgs.python3} ${./hold_session_terminal.py} 2 2";
        };
      };
    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ./check.py;
}
