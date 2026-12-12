{
  self,
  inputs,
  lib,
  ...
}:
let
  sampleMachines = import ../vm-tests/nixos {
    inherit lib;
    bootvineModule = self.nixosModules.bootvine;
  };
in
{
  flake.nixosConfigurations = lib.mapAttrs' (
    machineName: _:
    lib.nameValuePair "sample-${machineName}" (sampleMachines.nixosSystemFor "x86_64-linux" machineName)
  ) sampleMachines.machines;

  flake.lib = { inherit (sampleMachines) publishedRecordingChecks vmFlowChecks; };

  perSystem =
    {
      config,
      pkgs,
      system,
      ...
    }:
    {
      packages.kmscon-upstream = pkgs.callPackage ../nix/kmscon-upstream.nix {
        kmsconUpstreamSource = inputs.kmscon-upstream;
      };

      packages.sample-unit-files = pkgs.callPackage ../vm-tests/nixos/features/sample-unit-files.nix {
        inherit (sampleMachines) sampleUnits;
      };

      apps =
        lib.mapAttrs' (
          machineName: machineDescription:
          lib.nameValuePair "sample-vm-${machineName}" {
            type = "app";
            meta.description = "Boot the ${machineName} sample machine in QEMU: ${machineDescription}";
            program = lib.getExe (sampleMachines.nixosSystemFor system machineName).config.system.build.vm;
          }
        ) sampleMachines.machineDescriptions
        // {
          sample-vm-slow-services = config.apps.sample-vm-greetd-login;
        };

      checks = lib.mapAttrs' (checkName: check: lib.nameValuePair "vm-${checkName}" check) (
        sampleMachines.checksFor {
          inherit pkgs;
          scriptedDemos = config.packages.scripted-demos;
          kmsconUpstream = config.packages.kmscon-upstream;
        }
      );
    };
}
