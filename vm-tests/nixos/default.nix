{ lib, bootvineModule }:
let
  machineModule = machineName: {
    imports = [
      bootvineModule
      ./features/base-system.nix
      ./machines/${machineName}.nix
    ];
    networking.hostName = "bootvine-${machineName}";
  };

  machineDescriptions = {
    greetd-login = "slow and failing units, a held initrd probe and a tuigreet login";
    getty-login = "the slow units without a display manager, handing over at the default target";
    luks-volume = "a LUKS volume unlocked in the initrd with the passphrase 'sample passphrase'";
    required-luks-volume = "a LUKS volume the initrd needs, dropping to emergency mode after a wrong passphrase";
    failing-units = "units that fail in every way systemd reports, each with journal messages";
    hibernation-swap = "a swap disk to hibernate to, showing the kernel's image loading progress on resume";
    sddm-autologin = "the slow units behind SDDM, logging in to a Plasma Wayland session";
    plasma-greeter = "the slow units behind the Plasma Login Manager greeter";
    kmscon-getty-login = "the getty login machine with bootvine drawn by kmscon in a Nerd Font";
    kmscon-luks-volume = "the LUKS volume machine with bootvine drawn by kmscon in a TrueType font without Nerd Font glyphs";
  };

  machines = lib.mapAttrs (machineName: _: machineModule machineName) machineDescriptions;
  heldBoot = [ ./features/held-boot.nix ];

  flowPairs = [
    {
      flow = "boot-to-login";
      machineName = "greetd-login";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "boot-to-login";
      machineName = "getty-login";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "boot-to-login";
      machineName = "sddm-autologin";
      timeoutSeconds = 1800;
    }
    {
      flow = "boot-repeatedly";
      machineName = "plasma-greeter";
      timeoutSeconds = 1800;
    }
    {
      flow = "boot-to-login";
      machineName = "kmscon-getty-login";
      recording = "kept";
      publishedRecording = true;
      enableOCR = true;
    }
    {
      flow = "unlock-volume";
      machineName = "luks-volume";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "unlock-volume";
      machineName = "kmscon-luks-volume";
      recording = "kept";
      publishedRecording = true;
      enableOCR = true;
    }
    {
      flow = "fail-unlock";
      machineName = "required-luks-volume";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "kill-viewer";
      machineName = "luks-volume";
    }
    {
      flow = "show-failures";
      machineName = "failing-units";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "enter-emergency";
      machineName = "getty-login";
      checkModules = heldBoot;
    }
    {
      flow = "answer-prompts";
      machineName = "getty-login";
      checkModules = heldBoot;
    }
    {
      flow = "disturb-console";
      machineName = "getty-login";
      checkModules = heldBoot;
    }
    {
      flow = "contest-terminal";
      machineName = "getty-login";
    }
    {
      flow = "switch-greeter-early";
      machineName = "getty-login";
    }
    {
      flow = "leave-viewer";
      machineName = "getty-login";
      checkModules = heldBoot;
    }
    {
      flow = "restart-manager";
      machineName = "getty-login";
      checkModules = heldBoot;
    }
    {
      flow = "restart-machine";
      machineName = "getty-login";
    }
    {
      flow = "resume-hibernation";
      machineName = "hibernation-swap";
      publishedRecording = true;
      timeoutSeconds = 1200;
    }
    {
      flow = "play-demo";
      machineName = "kmscon";
      recording = "kept";
    }
  ];

  checkNameOf = pair: "${pair.flow}-on-${pair.machineName}";
in
{
  inherit machines machineDescriptions;

  publishedRecordingChecks = lib.listToAttrs (
    map (pair: lib.nameValuePair pair.machineName "vm-${checkNameOf pair}") (
      lib.filter (pair: pair.publishedRecording or false) flowPairs
    )
  );

  sampleUnits = import ./features/sample-units.nix;

  nixosSystemFor =
    system: machineName:
    lib.nixosSystem {
      inherit system;
      modules = [
        machines.${machineName}
        (import ./features/interactive-vm.nix machineName)
      ];
    };

  checksFor =
    { pkgs, scriptedDemos }:
    let
      flowCheck = import ./flow-check.nix { inherit lib pkgs; };
      checkMachines = machines // {
        kmscon = import ./machines/kmscon.nix { inherit scriptedDemos; };
      };
      checkFor =
        pair:
        let
          flowPath = ./flows/${pair.flow}/${pair.machineName};
          flowModule = flowPath + ".nix";
        in
        flowCheck (
          removeAttrs pair [
            "machineName"
            "publishedRecording"
          ]
          // {
            checkName = checkNameOf pair;
            flow = flowPath + ".py";
            machine = checkMachines.${pair.machineName};
            checkModules =
              (pair.checkModules or [ ]) ++ lib.optional (builtins.pathExists flowModule) flowModule;
          }
        );
    in
    lib.listToAttrs (map (pair: lib.nameValuePair (checkNameOf pair) (checkFor pair)) flowPairs);
}
