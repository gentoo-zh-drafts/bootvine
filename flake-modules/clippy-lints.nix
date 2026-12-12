{
  perSystem =
    {
      config,
      craneLib,
      craneSourceArgs,
      ...
    }:
    {
      checks.lint-clippy = craneLib.cargoClippy (
        craneSourceArgs
        // {
          cargoArtifacts = config.packages.bootvine-dependencies;
          cargoClippyExtraArgs = "--workspace --all-targets -- --deny warnings";
        }
      );
      checks.lint-clippy-openrc = craneLib.cargoClippy (
        craneSourceArgs
        // {
          pname = "bootvine-openrc";
          cargoArtifacts = config.packages.bootvine-dependencies;
          cargoClippyExtraArgs = "-p bootvine --all-targets --no-default-features --features openrc -- --deny warnings";
        }
      );
    };
}
