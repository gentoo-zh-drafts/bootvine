{ lib }:
lib.fileset.toSource {
  root = ../.;
  fileset = lib.fileset.unions (
    [
      ../Cargo.toml
      ../Cargo.lock
      ../.rustfmt.toml
      ../.clippy.toml
    ]
    ++ map (memberName: ../. + "/${memberName}") (lib.importTOML ../Cargo.toml).workspace.members
  );
}
