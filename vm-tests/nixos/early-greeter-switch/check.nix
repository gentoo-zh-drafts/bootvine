{ machine, pkgs }:
{
  name = "bootvine-early-greeter-switch";

  nodes.machine =
    { lib, ... }:
    {
      imports = [
        machine
        ../shared/unit-holds.nix
      ];
      bootvineCheck.unitHolds.greeter-gate = "start";
      systemd = {
        defaultUnit = "graphical.target";
        services = {
          greeter-gate = {
            wantedBy = [ "multi-user.target" ];
            serviceConfig.Type = "oneshot";
          };
          sample-greeter = {
            aliases = [ "display-manager.service" ];
            wantedBy = [ "graphical.target" ];
            after = [
              "greeter-gate.service"
              "systemd-user-sessions.service"
            ];
            conflicts = [ "getty@tty1.service" ];
            serviceConfig.ExecStart = "/bin/sh -c '${pkgs.kbd}/bin/chvt 1; echo switched to tty1; exec ${pkgs.coreutils}/bin/sleep infinity'";
          };
        };
      };
    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ./check.py;
}
