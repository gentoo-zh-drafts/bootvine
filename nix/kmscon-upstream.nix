{
  kmscon,
  pam,
  rustc,
  cargo,
  rustPlatform,
  kmsconUpstreamSource,
}:
kmscon.overrideAttrs (previousAttrs: {
  src = kmsconUpstreamSource;
  mesonFlags = (previousAttrs.mesonFlags or [ ]) ++ [
    "-Ddracut=disabled"
    "-Db_lto=false"
  ];
  buildInputs = previousAttrs.buildInputs ++ [ pam ];
  nativeBuildInputs = previousAttrs.nativeBuildInputs ++ [
    rustc
    cargo
  ];
  postUnpack = ''
    cp -rL --no-preserve=mode ${
      rustPlatform.importCargoLock { lockFile = "${kmsconUpstreamSource}/Cargo.lock"; }
    }/. $sourceRoot/subprojects/
  '';
})
