{
  perSystem =
    {
      config,
      pkgs,
      craneLib,
      ...
    }:
    {
      devShells.default = craneLib.devShell {
        inputsFrom = [
          config.packages.bootvine
          config.devShells.ci-cargo
          config.devShells.ci-recordings
        ];
        packages = [ pkgs.git-cliff ];
        inherit (config.devShells.ci-recordings) FONTCONFIG_FILE;
      };
    };
}
