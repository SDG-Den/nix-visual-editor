{
  lib,
  rustPlatform,
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  libadwaita,
  glib,
  xvfb-run,
}:

rustPlatform.buildRustPackage {
  pname = "nix-visual-editor";
  version = "0.1.0";

  src = lib.cleanSourceWith {
    src = ./.;
    filter =
      path: _type:
      let
        base = baseNameOf (toString path);
      in
      !(builtins.elem base [
        "target"
        "result"
        ".direnv"
        ".git"
        "docs"
      ]);
  };

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
    xvfb-run
  ];

  buildInputs = [
    gtk4
    libadwaita
    glib
  ];

  preCheck = ''
    export HOME="$(mktemp -d)"
    export XDG_RUNTIME_DIR="$(mktemp -d)"
    export XDG_CACHE_HOME="$(mktemp -d)"
  '';

  checkPhase = ''
    runHook preCheck
    xvfb-run -a cargo test --workspace --locked
    runHook postCheck
  '';

  meta = {
    description = "Visual editor for Nix";
    license = lib.licenses.mit;
    mainProgram = "nix-visual-editor";
    platforms = lib.platforms.linux;
  };
}
