{ pkgs, scriptedDemos }:
let
  demoFont = "JetBrainsMono Nerd Font Mono";
  demoFontsConf = pkgs.makeFontsConf {
    fontDirectories = [ pkgs.nerd-fonts.jetbrains-mono ];
    impureFontDirectories = [ ];
    includes = [ ];
  };
in
{
  name = "bootvine-kmscon-scripted-demo";

  nodes.machine =
    { lib, utils, ... }:
    {
      imports = [ ../shared/recorded-display.nix ];

      system.stateVersion = "26.05";

      systemd.services.scripted-demo-in-kmscon = {
        wantedBy = [ "multi-user.target" ];
        after = [ "systemd-user-sessions.service" ];
        environment = {
          FONTCONFIG_FILE = "${demoFontsConf}";
          XKB_CONFIG_ROOT = "${pkgs.xkeyboard_config}/share/X11/xkb";
        };
        serviceConfig = {
          Type = "simple";
          ExecStart = utils.escapeSystemdExecArgs [
            (lib.getExe pkgs.kmscon)
            "--vt=2"
            "--switchvt"
            "--oneshot"
            "--no-issue"
            "--no-reset-env"
            "--no-mouse"
            "--font-name=${demoFont}"
            "--login"
            "--"
            "${scriptedDemos}/bin/scripted-boot"
            "--nerd-font"
          ];
          StandardInput = "null";
          StandardOutput = "journal";
        };
      };
    };

  testScript = builtins.readFile ../shared/screen_recording.py + builtins.readFile ./check.py;
}
