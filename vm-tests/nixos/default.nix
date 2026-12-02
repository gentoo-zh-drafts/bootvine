{ lib, bootvineModule }:
let
  machineModule = machineName: {
    imports = [
      bootvineModule
      ./shared/common.nix
      ./${machineName}/machine.nix
    ];
    networking.hostName = "bootvine-${machineName}";
  };

  machineDescriptions = {
    slow-services = "slow and failing units, a held initrd probe and a tuigreet login";
    text-console = "the slow units without a display manager, handing over at the default target";
    encrypted-volume = "a LUKS volume unlocked in the initrd with the passphrase 'sample passphrase'";
    failed-unlock = "a LUKS volume the initrd needs, dropping to emergency mode after a wrong passphrase";
    failures = "units that fail in every way systemd reports, each with journal messages";
    hibernate-resume = "a swap disk to hibernate to, showing the kernel's image loading progress on resume";
    plasma-session = "the slow units behind SDDM, logging in to a Plasma Wayland session";
    plasma-login = "the slow units behind the Plasma Login Manager greeter";
    kmscon-console = "the text console machine with bootvine drawn by kmscon in a Nerd Font";
    kmscon-encrypted-volume = "the LUKS volume machine with bootvine drawn by kmscon in a TrueType font without Nerd Font glyphs";
  };

  heldBootChecks = [
    "manager-restart"
    "leaving-early"
    "console-interference"
    "password-prompts"
    "stage-two-emergency"
    "soft-reboot"
  ];

  machines = lib.mapAttrs (machineName: _: machineModule machineName) machineDescriptions;
in
{
  inherit machines machineDescriptions;

  sampleUnits = import ./slow-services/sample-units.nix;

  nixosSystemFor =
    system: machineName:
    lib.nixosSystem {
      inherit system;
      modules = [
        machines.${machineName}
        (import ./shared/interactive-vm.nix machineName)
      ];
    };

  checksFor =
    pkgs:
    lib.mapAttrs (
      machineName: machine:
      pkgs.testers.runNixOSTest (import ./${machineName}/check.nix { inherit machine pkgs; })
    ) machines
    // {
      crash-recovery = pkgs.testers.runNixOSTest (
        import ./crash-recovery/check.nix {
          machine = machines.encrypted-volume;
          inherit pkgs;
        }
      );
      early-greeter-switch = pkgs.testers.runNixOSTest (
        import ./early-greeter-switch/check.nix {
          machine = machines.text-console;
          inherit pkgs;
        }
      );
    }
    // lib.genAttrs heldBootChecks (
      checkName:
      pkgs.testers.runNixOSTest (
        import ./${checkName}/check.nix {
          machine = machines.text-console;
          inherit pkgs;
        }
      )
    )
    // {
      contested-switch = pkgs.testers.runNixOSTest (
        import ./contested-switch/check.nix {
          machine = machines.text-console;
          inherit pkgs;
        }
      );
    };
}
