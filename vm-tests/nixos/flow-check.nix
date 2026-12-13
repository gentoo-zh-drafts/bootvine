{ lib, pkgs }:
let
  secretDisk = import ./features/secret-disk.nix { inherit pkgs; };
  helpers = [
    ./helpers/console_screen.py
    ./helpers/unit_states.py
    ./helpers/held_boot.py
    ./helpers/screen_recording.py
    ./helpers/session_terminal.py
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
    ./features/unit-holds.nix
  ]
  ++ lib.optional (recording == "kept") ./features/recorded-display.nix
  ++ checkModules;

  testScript = ''
    PASSPHRASE = "${secretDisk.passphrase}"

  ''
  + scriptOf (helpers ++ [ flow ])
  + "\n\nassert_no_panic_after_flow()\n";
}
