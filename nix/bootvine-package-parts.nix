{ lib }:
let
  bootvineManifest = lib.importTOML ../bootvine/Cargo.toml;
in
{
  pname = "bootvine";
  inherit (bootvineManifest.package) version;
  src = import ./source-files.nix { inherit lib; };
  strictDeps = true;

  postInstall = ''
    mkdir -p $out/lib/systemd/system $out/share/bootvine
    cp -r bootvine-systemd-link/system-files/systemd/{bootvine.service,bootvine-shutdown.service,systemd-hibernate-resume.service.d} \
      $out/lib/systemd/system/
    cp -r bootvine-systemd-link/system-files/systemd/kmscon $out/share/bootvine/kmscon
    substituteInPlace $(find $out/lib/systemd $out/share/bootvine -type f) \
      --replace-fail /usr/bin/bootvine $out/bin/bootvine
    install -Dm755 bootvine-systemd-link/system-files/dracut/90bootvine/module-setup.sh \
      $out/lib/dracut/modules.d/90bootvine/module-setup.sh
    install -Dm644 bootvine-systemd-link/system-files/mkinitcpio/install/sd-bootvine \
      $out/lib/initcpio/install/sd-bootvine
  '';

  meta = {
    description = "Live dependency tree of systemd jobs on the boot console";
    homepage = "https://codeberg.org/wvhulle/bootvine";
    mainProgram = "bootvine";
    platforms = lib.platforms.linux;
    license = lib.getLicenseFromSpdxId bootvineManifest.package.license;
  };
}
