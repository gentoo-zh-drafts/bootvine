{
  perSystem =
    {
      config,
      lib,
      pkgs,
      system,
      ...
    }:
    {
      checks = lib.optionalAttrs (system == "x86_64-linux") {
        vm-alpine-openrc = import ../vm-tests/distributions/alpine-openrc/check.nix {
          inherit lib pkgs;
          staticBootvine = config.packages.bootvine-static-openrc;
        };
        vm-fedora-dracut = import ../vm-tests/distributions/fedora-dracut/check.nix {
          inherit lib pkgs;
          staticBootvine = config.packages.bootvine-static-systemd;
        };
      };
    };
}
