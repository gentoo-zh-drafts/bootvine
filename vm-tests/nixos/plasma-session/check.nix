{ machine, pkgs }:
{
  name = "bootvine-plasma-session";

  nodes.machine =
    { config, lib, ... }:
    let
      slowSessionExit = pkgs.writeShellScript "slow-session-exit" ''
        trap 'sleep 4; exit' TERM HUP
        while true; do sleep 1; done
      '';
      sessionWithSlowExit = pkgs.writeShellScript "wayland-session-with-slow-exit" ''
        ${slowSessionExit} &
        exec ${config.services.displayManager.sddm.package}/share/sddm/scripts/wayland-session "$@"
      '';
    in
    {
      imports = [
        machine
        ../shared/unit-holds.nix
      ];
      services.displayManager.sddm.settings.Wayland.SessionCommand = toString sessionWithSlowExit;
      virtualisation = {
        memorySize = 4096;
        cores = 4;
      };
      bootvineCheck.unitHolds.sample-database = "stop";
    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ./check.py;
}
