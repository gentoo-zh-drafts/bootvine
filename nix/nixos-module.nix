{
  config,
  lib,
  pkgs,
  utils,
  ...
}:
let
  cfg = config.services.bootvine;
  settingsFormat = pkgs.formats.toml { };
  themeCfg = cfg.theme;
  base16SlotNames = map (digit: "base0${digit}") [
    "0"
    "1"
    "2"
    "3"
    "4"
    "5"
    "6"
    "7"
    "8"
    "9"
    "A"
    "B"
    "C"
    "D"
    "E"
    "F"
  ];
  stylixSuppliesSlots = config ? stylix && (config.stylix.enable or false) && themeCfg.name == null;
  chosenSlotColor =
    slot:
    if themeCfg.${slot} != null then
      themeCfg.${slot}
    else if stylixSuppliesSlots then
      config.lib.stylix.colors.${slot}
    else
      null;
  themeSlotColors = lib.mapAttrs (_: color: "#${lib.removePrefix "#" color}") (
    lib.filterAttrs (_: color: color != null) (lib.genAttrs base16SlotNames chosenSlotColor)
  );
  schemeDirectory = pkgs.runCommand "bootvine-base16-scheme" { } ''
    install -D -m 444 ${themeCfg.package}/share/themes/${themeCfg.name}.yaml $out/${themeCfg.name}.yaml
  '';
  namedThemeSettings = lib.optionalAttrs (themeCfg.name != null) {
    inherit (themeCfg) name;
    scheme-directory = "${schemeDirectory}";
  };
  themeSettings = namedThemeSettings // themeSlotColors;
  effectiveSettings = lib.recursiveUpdate (lib.optionalAttrs (themeSettings != { }) {
    theme = themeSettings;
  }) cfg.settings;
  uncheckedConfigFile = settingsFormat.generate "bootvine-unchecked.toml" effectiveSettings;
  canRunPackage = pkgs.stdenv.buildPlatform.canExecute pkgs.stdenv.hostPlatform;
  configFile = pkgs.runCommand "bootvine.toml" { } ''
    ${lib.optionalString canRunPackage "${lib.getExe cfg.package} check ${uncheckedConfigFile}"}
    cp ${uncheckedConfigFile} $out
  '';
  hasSettings = effectiveSettings != { };
  kmsconCfg = cfg.kmscon;
  systemKmscon = config.services.kmscon;
  kmsconFontName = systemKmscon.config.font-name or "monospace";
  kmsconXkbSettings = lib.optionalAttrs systemKmscon.useXkbConfig (
    lib.filterAttrs (_: value: value != "") {
      xkb-layout = config.services.xserver.xkb.layout;
      xkb-model = config.services.xserver.xkb.model;
      xkb-options = config.services.xserver.xkb.options;
      xkb-variant = config.services.xserver.xkb.variant;
    }
  );
  kmsconConfigFormat = pkgs.formats.keyValue {
    mkKeyValue =
      setting: value:
      if lib.isBool value then
        lib.optionalString (!value) "no-" + setting
      else
        "${setting}=${toString value}";
  };
  kmsconFlatSettings =
    kmsconXkbSettings
    // lib.filterAttrs (_: value: value != null) systemKmscon.config
    // {
      hwaccel = false;
      libseat = false;
    };
  kmsconConfigDirectory = pkgs.linkFarm "bootvine-kmscon-config" {
    "kmscon.conf" = kmsconConfigFormat.generate "kmscon.conf" kmsconFlatSettings;
  };
  kmsconTomlPaths = {
    font-name = [
      "font"
      "name"
    ];
    font-size = [
      "font"
      "size"
    ];
    font-engine = [
      "font"
      "engine"
    ];
    palette = [
      "palette"
      "name"
    ];
    xkb-layout = [
      "keyboard"
      "layout"
    ];
    xkb-model = [
      "keyboard"
      "model"
    ];
    xkb-variant = [
      "keyboard"
      "variant"
    ];
    xkb-options = [
      "keyboard"
      "options"
    ];
    hwaccel = [
      "video"
      "hwaccel"
    ];
    drm = [
      "video"
      "drm"
    ];
    libseat = [ "libseat" ];
  };
  kmsconUnmappedSettings = lib.attrNames (
    lib.removeAttrs kmsconFlatSettings (lib.attrNames kmsconTomlPaths)
  );
  kmsconTomlSettings =
    lib.foldl' lib.recursiveUpdate
      {
        terminal.reset-env = false;
        mouse.enabled = false;
      }
      (
        lib.mapAttrsToList (setting: value: lib.setAttrByPath kmsconTomlPaths.${setting} value) (
          lib.intersectAttrs kmsconTomlPaths kmsconFlatSettings
        )
      );
  kmsconTomlFile = settingsFormat.generate "bootvine-kmscon.toml" kmsconTomlSettings;
  kmsconLaunchArguments = {
    conf = [
      "--configdir=${kmsconConfigDirectory}"
      "--vt=12"
      "--switchvt"
      "--oneshot"
      "--no-issue"
      "--no-reset-env"
      "--no-mouse"
    ];
    toml = [
      "--config=${kmsconTomlFile}"
      "--vt=12"
      "--switchvt"
      "--oneshot"
      "--no-issue"
    ];
  };
  kmsconConfigSource =
    {
      conf = kmsconConfigDirectory;
      toml = kmsconTomlFile;
    }
    .${kmsconCfg.configFormat};
  fontFileCopyingPackage =
    if canRunPackage then cfg.package else pkgs.buildPackages.callPackage ./package.nix { };
  kmsconFontFiles =
    pkgs.runCommand "bootvine-kmscon-fonts"
      {
        BOOTVINE_FONTCONFIG_LIBRARY = "${lib.getLib pkgs.buildPackages.fontconfig}/lib/libfontconfig.so.1";
        FONTCONFIG_FILE = pkgs.makeFontsConf {
          fontDirectories = config.fonts.packages;
          impureFontDirectories = [ ];
          includes = [ "${config.environment.etc.fonts.source}/conf.d" ];
        };
      }
      ''
        export XDG_CACHE_HOME=$TMPDIR
        ${lib.getExe fontFileCopyingPackage} copy-font-files ${lib.escapeShellArg kmsconFontName} $out
      '';
  kmsconFontsConf = pkgs.makeFontsConf {
    fontDirectories = [ kmsconFontFiles ];
    impureFontDirectories = [ ];
    includes = [ ];
  };
  kmsconService = bootvineArguments: {
    unitConfig.SurviveFinalKillSignal = true;
    environment = {
      BOOTVINE_TERMINAL_FONT = kmsconFontName;
      COLORTERM = "truecolor";
      DBUS_SYSTEM_BUS_ADDRESS = "null";
      FONTCONFIG_FILE = "${kmsconFontsConf}";
      BOOTVINE_FONTCONFIG_LIBRARY = "${lib.getLib pkgs.fontconfig}/lib/libfontconfig.so.1";
      XKB_CONFIG_ROOT = "${pkgs.xkeyboard_config}/share/X11/xkb";
    };
    serviceConfig = {
      ExecStart = [
        ""
        (utils.escapeSystemdExecArgs (
          [
            (lib.getExe systemKmscon.package)
          ]
          ++ kmsconLaunchArguments.${kmsconCfg.configFormat}
          ++ [
            "--login"
            "--"
            (lib.getExe cfg.package)
          ]
          ++ bootvineArguments
        ))
      ];
      StandardInput = "null";
      StandardOutput = "journal";
    };
  };
  kmsconBootService =
    systemctl:
    lib.recursiveUpdate (kmsconService [ ]) {
      after = [
        "systemd-udevd.service"
        "systemd-udev-trigger.service"
        "systemd-ask-password-console.path"
      ];
      serviceConfig = {
        ExecStartPre = "-${systemctl} --no-block stop systemd-ask-password-console.path systemd-ask-password-console.service";
        ExecStopPost = "-${systemctl} --no-block start systemd-ask-password-console.path";
      };
    };
  stageTwoSystemctl = lib.getExe' config.systemd.package "systemctl";
  initrdSystemctl = lib.getExe' config.boot.initrd.systemd.package "systemctl";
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
        palette.running = "base0A";
        timing.keep-final-frame-for = "500ms";
      };
      description = ''
        Written to {file}`/etc/bootvine.toml`, in the real root and the
        initrd. `bootvine defaults --format nix` prints every key with its
        default; the build fails if `bootvine check` rejects the result.
      '';
    };

    theme = lib.mkOption {
      type = lib.types.submodule {
        options = {
          name = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            example = "catppuccin-mocha";
            description = ''
              A base16 scheme from {option}`services.bootvine.theme.package`,
              by file name without `.yaml`. Only that scheme file goes into
              the initrd. `null` keeps the built-in Nord. bootvine draws
              the theme only on a truecolor terminal, such as kmscon.
            '';
          };
          package = lib.mkPackageOption pkgs "base16-schemes" { };
        }
        // lib.genAttrs base16SlotNames (
          slot:
          lib.mkOption {
            type = lib.types.nullOr (lib.types.strMatching "#?[0-9a-fA-F]{6}");
            default = null;
            example = "#f38ba8";
            description = ''
              Colour of the base16 slot ${slot}, with or without `#`. It takes
              precedence over the slot of the scheme named in
              {option}`services.bootvine.theme.name`.
            '';
          }
        );
      };
      default = { };
      example = lib.literalExpression ''
        {
          name = "catppuccin-mocha";
          base09 = "#f9e2af";
        }
      '';
      description = ''
        The base16 theme bootvine draws with on a truecolor terminal, written
        to the `[theme]` table of {file}`/etc/bootvine.toml`. Without a name and
        with Stylix enabled, the slots default to Stylix's colours. An explicit
        `theme` in {option}`services.bootvine.settings` takes precedence.
      '';
    };

    kmscon.enable = lib.mkOption {
      type = lib.types.bool;
      default = systemKmscon.enable;
      defaultText = lib.literalExpression "config.services.kmscon.enable";
      description = ''
        Whether to run bootvine inside kmscon on its virtual terminal, in the
        initrd and for shutdown, so it draws with an anti-aliased TrueType font
        instead of the kernel's bitmap console font. kmscon's package, font and
        keyboard layout come from {option}`services.kmscon`, and the font from
        {option}`fonts.packages`; only its regular and bold files go into the
        initrd, along with kmscon and its libraries.
      '';
    };

    kmscon.configFormat = lib.mkOption {
      type = lib.types.enum [
        "conf"
        "toml"
      ];
      default = if lib.versionOlder "10.1.2" systemKmscon.package.version then "toml" else "conf";
      defaultText = lib.literalExpression ''
        if lib.versionOlder "10.1.2" config.services.kmscon.package.version then "toml" else "conf"
      '';
      description = ''
        How bootvine configures kmscon. `conf` writes a {file}`kmscon.conf`
        and passes `--configdir`, `--no-reset-env` and `--no-mouse`, for kmscon
        10.1.2 and older. `toml` writes a {file}`kmscon.toml` and passes
        `--config`, for kmscon with the rewritten configuration, which ignores
        the old options and would reset bootvine's environment. Builds of
        kmscon from git after 10.1.2 still report version 10.1.2 and need
        `toml` set explicitly. The `services.kmscon.config` keys `font-name`,
        `font-size`, `font-engine`, `palette`, `hwaccel`, `drm` and `xkb-*`
        are translated to the TOML tables.
      '';
    };
  };

  config = lib.mkIf cfg.enable (
    lib.mkMerge [
      {
        environment = {
          systemPackages = [ cfg.package ];
          etc."bootvine.toml" = lib.mkIf hasSettings { source = configFile; };
        };

        boot.kernelParams = [ "systemd.show_status=auto" ];

        systemd = {
          packages = [ cfg.package ];
          services.bootvine.wantedBy = [ "sysinit.target" ];
          services.bootvine-shutdown.wantedBy = [ "shutdown.target" ];
        };

        boot.initrd.systemd = {
          packages = [ cfg.package ];
          storePaths = [ (lib.getExe cfg.package) ] ++ lib.optional (themeCfg.name != null) schemeDirectory;
          services.bootvine.wantedBy = [ "sysinit.target" ];
          contents."/etc/bootvine.toml" = lib.mkIf hasSettings { source = configFile; };
        };
      }
      (lib.mkIf kmsconCfg.enable {
        assertions = [
          {
            assertion = config.fonts.fontconfig.enable;
            message = "services.bootvine.kmscon needs fonts.fontconfig.enable to pick kmscon's font.";
          }
        ];

        warnings =
          lib.optional (kmsconCfg.configFormat == "toml" && kmsconUnmappedSettings != [ ])
            "services.bootvine.kmscon.configFormat = \"toml\" has no kmscon.toml setting for services.kmscon.config keys ${lib.concatStringsSep ", " kmsconUnmappedSettings}; bootvine's kmscon ignores them.";

        systemd.services = {
          bootvine = kmsconBootService stageTwoSystemctl;
          bootvine-shutdown = kmsconService [ "--shutdown" ];
        };

        boot.initrd.kernelModules = [ "evdev" ];

        boot.initrd.systemd = {
          storePaths = [
            systemKmscon.package
            kmsconConfigSource
            kmsconFontsConf
            kmsconFontFiles
            (lib.getLib pkgs.fontconfig)
            pkgs.xkeyboard_config
            initrdSystemctl
          ];
          services.bootvine = kmsconBootService initrdSystemctl;
        };
      })
    ]
  );
}
