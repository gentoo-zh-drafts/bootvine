{
  perSystem =
    {
      lib,
      muslCraneLib,
      craneSourceArgs,
      ...
    }:
    let
      staticBootvineFor =
        serviceManagerFeature:
        muslCraneLib.buildPackage {
          inherit (craneSourceArgs) src strictDeps version;
          pname = "bootvine-static-${serviceManagerFeature}";
          CARGO_BUILD_TARGET = "x86_64-unknown-linux-musl";
          CARGO_BUILD_RUSTFLAGS = "-C target-feature=+crt-static";
          cargoExtraArgs = "-p bootvine --no-default-features --features ${serviceManagerFeature}";
          doCheck = false;
          meta.mainProgram = "bootvine";
        };
    in
    {
      packages = lib.genAttrs' [ "systemd" "openrc" ] (
        serviceManagerFeature:
        lib.nameValuePair "bootvine-static-${serviceManagerFeature}" (
          staticBootvineFor serviceManagerFeature
        )
      );
    };
}
