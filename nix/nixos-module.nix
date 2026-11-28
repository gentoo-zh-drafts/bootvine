{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.bootvine;
  settingsFormat = pkgs.formats.toml { };
  uncheckedConfigFile = settingsFormat.generate "bootvine-unchecked.toml" cfg.settings;
  canRunPackage = pkgs.stdenv.buildPlatform.canExecute pkgs.stdenv.hostPlatform;
  configFile = pkgs.runCommand "bootvine.toml" { } ''
    ${lib.optionalString canRunPackage "${lib.getExe cfg.package} check ${uncheckedConfigFile}"}
    cp ${uncheckedConfigFile} $out
  '';
  hasSettings = cfg.settings != { };
  kmsconCfg = cfg.kmscon;
  kmsconFontsConf = pkgs.writeText "bootvine-kmscon-fonts.conf" ''
    <?xml version="1.0"?>
    <!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
    <fontconfig>
      <dir>${kmsconCfg.font.package}/share/fonts</dir>
      <cachedir>/run/bootvine/fontconfig</cachedir>
    </fontconfig>
  '';
  kmsconDropIns = pkgs.runCommand "bootvine-kmscon-drop-ins" { } ''
    mkdir -p $out/lib/systemd
    cp -r ${cfg.package}/share/bootvine/kmscon $out/lib/systemd/system
    chmod -R u+w $out/lib/systemd/system
    for drop_in in $out/lib/systemd/system/*.d/kmscon.conf; do
      substituteInPlace $drop_in --replace-fail /usr/bin/kmscon ${lib.getExe kmsconCfg.package}
    done
  '';
  kmsconEnvironment = {
    BOOTVINE_TERMINAL_FONT = kmsconCfg.font.name;
    BOOTVINE_TERMINAL_FONT_SIZE = toString kmsconCfg.fontSize;
    FONTCONFIG_FILE = "${kmsconFontsConf}";
    LD_LIBRARY_PATH = "${lib.getLib pkgs.fontconfig}/lib";
    XKB_CONFIG_ROOT = "${pkgs.xkeyboard_config}/share/X11/xkb";
  };
in
{
  disabledModules = [ "services/system/bootvine.nix" ];

  options.services.bootvine = {
    enable = lib.mkEnableOption ''
      a live dependency tree of systemd jobs on the boot console. With a
      systemd initrd it starts there and survives the switch to the real root;
      otherwise it starts in stage 2. It hands the console back once the
      display manager switches to its terminal or the default target is
      reached, and comes back
      for shutdown until systemd hands over to systemd-shutdown
    '';

    package = lib.mkOption {
      type = lib.types.package;
      default = pkgs.callPackage ./package.nix { };
      defaultText = lib.literalExpression "pkgs.callPackage <bootvine/nix/package.nix> { }";
      description = "The bootvine package, which ships the systemd unit.";
    };

    settings = lib.mkOption {
      inherit (settingsFormat) type;
      default = { };
      example = {
        colors.tree.running-marker = "light-yellow";
        timing.keep-final-frame-for = "500ms";
      };
      description = ''
        Written to {file}`/etc/bootvine.toml`, in the real root and the
        initrd. `bootvine defaults --format nix` prints every key with its
        default; the build fails if `bootvine check` rejects the result.
      '';
    };

    kmscon = {
      enable = lib.mkEnableOption ''
        running bootvine inside kmscon on its virtual terminal, in the initrd
        and for shutdown, so it draws with an anti-aliased TrueType font and
        every Unicode glyph instead of the kernel's bitmap console font. This
        adds kmscon and its libraries to the initrd
      '';

      package = lib.mkPackageOption pkgs "kmscon" { };

      font = {
        package = lib.mkOption {
          type = lib.types.package;
          default = pkgs.dejavu_fonts;
          defaultText = lib.literalExpression "pkgs.dejavu_fonts";
          description = "The font package kmscon may use; only its fonts are copied to the initrd.";
        };

        name = lib.mkOption {
          type = lib.types.str;
          default = "DejaVu Sans Mono";
          description = "The fontconfig family name of a monospace font in {option}`services.bootvine.kmscon.font.package`.";
        };
      };

      fontSize = lib.mkOption {
        type = lib.types.ints.unsigned;
        default = 0;
        description = "The font size in pixels; 0 lets kmscon choose one from the screen resolution.";
      };
    };
  };

  config = lib.mkIf cfg.enable (
    lib.mkMerge [
      {
        environment = {
          systemPackages = [ cfg.package ];
          etc."bootvine.toml" = lib.mkIf hasSettings { source = configFile; };
        };

        systemd = {
          packages = [ cfg.package ];
          services.bootvine.wantedBy = [ "sysinit.target" ];
          services.bootvine-shutdown.wantedBy = [ "shutdown.target" ];
        };

        boot.initrd.systemd = {
          packages = [ cfg.package ];
          storePaths = [ (lib.getExe cfg.package) ];
          services.bootvine.wantedBy = [ "sysinit.target" ];
          contents."/etc/bootvine.toml" = lib.mkIf hasSettings { source = configFile; };
        };
      }
      (lib.mkIf kmsconCfg.enable {
        systemd = {
          packages = [ kmsconDropIns ];
          services.bootvine.environment = kmsconEnvironment;
          services.bootvine-shutdown.environment = kmsconEnvironment;
        };

        boot.initrd.kernelModules = [ "evdev" ];

        boot.initrd.systemd = {
          packages = [ kmsconDropIns ];
          storePaths = [
            kmsconCfg.package
            kmsconFontsConf
            kmsconCfg.font.package
            (lib.getLib pkgs.fontconfig)
            pkgs.xkeyboard_config
          ];
          services.bootvine.environment = kmsconEnvironment;
        };
      })
    ]
  );
}
