{ machine, ... }:
{
  name = "bootvine-soft-reboot";

  nodes.machine =
    { lib, ... }:
    {
      imports = [ machine ];
      systemd.services = {
        sample-database.serviceConfig.ExecStop = lib.mkForce "/bin/sh -c 'until [ -e /run/release-sample-database ]; do sleep 0.1; done'";
        backdoor.before = [ "sample-database.service" ];
      };
    };

  testScript =
    builtins.readFile ../shared/console.py
    + builtins.readFile ../shared/unit_states.py
    + builtins.readFile ../shared/held_boot.py
    + builtins.readFile ./check.py;
}
