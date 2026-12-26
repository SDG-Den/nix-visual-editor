{
  mkShell,
  rustc,
  cargo,
  rust-analyzer,
}:

mkShell {
  packages = [
    rustc
    cargo
    rust-analyzer
  ];
}
