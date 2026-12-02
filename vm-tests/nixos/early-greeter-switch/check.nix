{ machine, pkgs }:
{
  name = "bootvine-early-greeter-switch";

  nodes.machine =
    { lib, ... }:
    {
      imports = [ machine ];
      systemd = {
        defaultUnit = "graphical.target";
        services = {
          greeter-gate = {
            wantedBy = [ "multi-user.target" ];
            serviceConfig = {
              Type = "oneshot";
              ExecStart = "/bin/sh -c 'until [ -e /run/release-greeter ]; do sleep 0.1; done'";
            };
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

  testScript = builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py + builtins.readFile ./check.py;
}
