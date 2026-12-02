{ machine, pkgs }:
let
  secretDisk = import ../encrypted-volume/secret-disk.nix { inherit pkgs; };
in
{
  name = "bootvine-crash-recovery";
  nodes.machine = {
    imports = [ machine ];

    testing.initrdBackdoor = true;

    boot.kernelParams = pkgs.lib.mkAfter [
      "systemd.show_status=yes"
      "console=tty0"
    ];

    virtualisation.qemu.drives = [ secretDisk.qemuDrive ];
  };

  testScript = ''
    PASSPHRASE = "${secretDisk.passphrase}"
  ''
  + builtins.readFile ../shared/unit_states.py
  + builtins.readFile ./check.py;
}
