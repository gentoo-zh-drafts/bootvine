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
    { pkgs, scriptedDemos }:
    let
      flowCheck = import ./flow-check.nix { inherit lib pkgs; };
      heldBoot = [ ./shared/held-boot.nix ];
      flows = {
        slow-services = {
          machine = machines.slow-services;
          recording = "kept";
        };
        text-console = {
          machine = machines.text-console;
          recording = "kept";
        };
        encrypted-volume = {
          machine = machines.encrypted-volume;
          recording = "kept";
        };
        failed-unlock = {
          machine = machines.failed-unlock;
          recording = "kept";
        };
        failures = {
          machine = machines.failures;
          recording = "kept";
        };
        hibernate-resume = {
          machine = machines.hibernate-resume;
          timeoutSeconds = 1200;
        };
        plasma-session = {
          machine = machines.plasma-session;
          timeoutSeconds = 1800;
        };
        plasma-login = {
          machine = machines.plasma-login;
          timeoutSeconds = 1800;
        };
        kmscon-console = {
          machine = machines.kmscon-console;
          recording = "kept";
          enableOCR = true;
        };
        kmscon-encrypted-volume = {
          machine = machines.kmscon-encrypted-volume;
          recording = "kept";
          enableOCR = true;
        };
        kmscon-scripted-demo = {
          machine = import ./kmscon-scripted-demo/machine.nix { inherit scriptedDemos; };
          recording = "kept";
        };
        crash-recovery.machine = machines.encrypted-volume;
        early-greeter-switch.machine = machines.text-console;
        contested-switch.machine = machines.text-console;
        soft-reboot.machine = machines.text-console;
        manager-restart = {
          machine = machines.text-console;
          checkModules = heldBoot;
        };
        leaving-early = {
          machine = machines.text-console;
          checkModules = heldBoot;
        };
        console-interference = {
          machine = machines.text-console;
          checkModules = heldBoot;
        };
        password-prompts = {
          machine = machines.text-console;
          checkModules = heldBoot;
        };
        stage-two-emergency = {
          machine = machines.text-console;
          checkModules = heldBoot;
        };
      };
    in
    lib.mapAttrs (
      checkName: pair:
      flowCheck (
        pair
        // {
          inherit checkName;
          flow = ./${checkName}/check.py;
          checkModules =
            (pair.checkModules or [ ])
            ++ lib.optional (builtins.pathExists ./${checkName}/check-machine.nix) ./${checkName}/check-machine.nix;
        }
      )
    ) flows;
}
