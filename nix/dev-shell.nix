{ pkgs }:

pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    pkg-config
    wrapGAppsHook4
  ];

  buildInputs = with pkgs; [
    gtk4
    libadwaita
    glib
  ];

  packages = with pkgs; [
    cargo
    rustc
    rustfmt
    clippy
    rust-analyzer
    xvfb-run
    nix
    python3
  ];

  RUST_SRC_PATH = pkgs.rustPlatform.rustLibSrc;
}
