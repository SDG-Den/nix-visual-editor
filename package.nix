{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "nix-visual-editor";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  meta = {
    description = "Visual editor for Nix";
    license = lib.licenses.mit;
    mainProgram = "nix-visual-editor";
  };
}
