{ lib, pkgs }:
let
  secretDisk = import ./encrypted-volume/secret-disk.nix { inherit pkgs; };
  helpers = [
    ./shared/console.py
    ./shared/unit_states.py
    ./shared/held_boot.py
    ./shared/screen_recording.py
  ];
  scriptOf = lib.concatMapStringsSep "\n\n" builtins.readFile;
in
{
  checkName,
  flow,
  machine,
  checkModules ? [ ],
  recording ? "none",
  enableOCR ? false,
  timeoutSeconds ? 600,
}:
assert lib.assertOneOf "recording" recording [
  "none"
  "kept"
];
pkgs.testers.runNixOSTest {
  name = "bootvine-${checkName}";
  inherit enableOCR;
  globalTimeout = timeoutSeconds;

  nodes.machine.imports = [
    machine
    ./shared/unit-holds.nix
  ]
  ++ lib.optional (recording == "kept") ./shared/recorded-display.nix
  ++ checkModules;

  testScript = ''
    PASSPHRASE = "${secretDisk.passphrase}"

  ''
  + scriptOf (helpers ++ [ flow ])
  + "\n\nassert_no_panic_if_running()\n";
}
