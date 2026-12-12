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
    gdm-plymouth = "GDM and GNOME behind Plymouth, with bootvine in stage 2 only, as on a default Ubuntu";
    plasma-greeter = "the slow units behind the Plasma Login Manager greeter";
    kmscon-getty-login = "the getty login machine with bootvine drawn by kmscon in a Nerd Font";
    kmscon-greetd-login = "the greetd login machine with bootvine drawn by kmscon in a Nerd Font";
    kmscon-luks-volume = "the LUKS volume machine with bootvine drawn by kmscon in a TrueType font without Nerd Font glyphs";
  };

  machines = lib.mapAttrs (machineName: _: machineModule machineName) machineDescriptions;
  heldBoot = [ ./features/held-boot.nix ];

  flowPairs = [
    {
      flow = "boot-to-login";
      machineName = "greetd-login";
      group = "quick";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "boot-to-login";
      machineName = "getty-login";
      group = "quick";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "boot-to-login";
      machineName = "sddm-autologin";
      group = "desktop";
      timeoutSeconds = 1800;
    }
    {
      flow = "boot-repeatedly";
      machineName = "plasma-greeter";
      group = "desktop";
      timeoutSeconds = 1800;
    }
    {
      flow = "boot-to-login";
      machineName = "kmscon-getty-login";
      group = "desktop";
      recording = "kept";
      publishedRecording = true;
      enableOCR = true;
    }
    {
      flow = "unlock-volume";
      machineName = "luks-volume";
      group = "quick";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "unlock-volume";
      machineName = "kmscon-luks-volume";
      group = "desktop";
      recording = "kept";
      publishedRecording = true;
      enableOCR = true;
    }
    {
      flow = "unlock-volume";
      machineName = "kmscon-upstream-luks-volume";
      flowScript = "kmscon-luks-volume";
      group = "desktop";
      recording = "kept";
      enableOCR = true;
    }
    {
      flow = "fail-unlock";
      machineName = "required-luks-volume";
      group = "quick";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "kill-viewer";
      machineName = "luks-volume";
      group = "quick";
    }
    {
      flow = "show-failures";
      machineName = "failing-units";
      group = "quick";
      recording = "kept";
      publishedRecording = true;
    }
    {
      flow = "enter-emergency";
      machineName = "getty-login";
      group = "quick";
      checkModules = heldBoot;
    }
    {
      flow = "answer-prompts";
      machineName = "getty-login";
      group = "quick";
      checkModules = heldBoot;
    }
    {
      flow = "disturb-console";
      machineName = "getty-login";
      group = "quick";
      checkModules = heldBoot;
    }
    {
      flow = "contest-terminal";
      machineName = "getty-login";
      group = "quick";
    }
    {
      flow = "contest-terminal";
      machineName = "kmscon-getty-login";
      group = "desktop";
      enableOCR = true;
    }
    {
      flow = "switch-greeter-early";
      machineName = "getty-login";
      group = "quick";
    }
    {
      flow = "leave-viewer";
      machineName = "getty-login";
      group = "quick";
      checkModules = heldBoot;
    }
    {
      flow = "restart-manager";
      machineName = "getty-login";
      group = "quick";
      checkModules = heldBoot;
    }
    {
      flow = "restart-machine";
      machineName = "getty-login";
      group = "power";
    }
    {
      flow = "resume-hibernation";
      machineName = "hibernation-swap";
      group = "power";
      publishedRecording = true;
      timeoutSeconds = 1200;
    }
    {
      flow = "play-demo";
      machineName = "kmscon";
      group = "desktop";
      recording = "kept";
    }
    {
      flow = "boot-to-login";
      machineName = "gdm-plymouth";
      group = "desktop";
      enableOCR = true;
      timeoutSeconds = 1800;
    }
    {
      flow = "boot-to-login";
      machineName = "kmscon-greetd-login";
      group = "desktop";
    }
    {
      flow = "unlock-during-root-switch";
      machineName = "luks-volume";
      group = "quick";
    }
    {
      flow = "enter-rescue";
      machineName = "getty-login";
      group = "quick";
      checkModules = heldBoot;
    }
    {
      flow = "boot-specialisation";
      machineName = "getty-login";
      group = "quick";
      checkModules = heldBoot;
    }
  ];

  flowDescriptions = {
    boot-to-login = "watch the boot, hand over to the login and watch the shutdown";
    boot-repeatedly = "reach the greeter on every boot";
    unlock-during-root-switch = "switch to the real root while a passphrase prompt is open";
    enter-rescue = "reach the rescue shell in stage 2";
    unlock-volume = "type the passphrase bootvine asks for";
    fail-unlock = "mistype a passphrase and land in the emergency shell";
    kill-viewer = "unlock the volume after bootvine was killed";
    show-failures = "read why each unit failed";
    enter-emergency = "reach the emergency shell in stage 2";
    answer-prompts = "answer passphrase prompts of every kind";
    disturb-console = "other programs write to the console bootvine draws on";
    contest-terminal = "shut down while a session holds its terminal";
    switch-greeter-early = "a greeter takes its terminal before bootvine hands over";
    leave-viewer = "leave bootvine early, by key or by signal";
    restart-manager = "PID 1 restarts or reloads during the boot";
    restart-machine = "soft-reboot and reboot the machine";
    resume-hibernation = "hibernate the machine and resume it";
    play-demo = "play the scripted demo in kmscon";
    boot-specialisation = "show the generation and the specialisation that was booted";
  };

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

  vmFlowChecks = map (pair: {
    check = "vm-${checkNameOf pair}";
    inherit (pair) flow group;
    machine = pair.machineName;
    description = flowDescriptions.${pair.flow};
  }) flowPairs;

  checksFor =
    {
      pkgs,
      scriptedDemos,
      kmsconUpstream,
    }:
    let
      flowCheck = import ./flow-check.nix { inherit lib pkgs; };
      checkMachines = machines // {
        kmscon = import ./machines/kmscon.nix { inherit scriptedDemos; };
        kmscon-upstream-luks-volume = {
          imports = [
            machines.kmscon-luks-volume
            (import ./machines/kmscon-upstream-luks-volume.nix { inherit kmsconUpstream; })
          ];
        };
      };
      checkFor =
        pair:
        let
          flowPath = ./flows/${pair.flow}/${pair.flowScript or pair.machineName};
          flowModule = flowPath + ".nix";
        in
        flowCheck (
          removeAttrs pair [
            "group"
            "flowScript"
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
