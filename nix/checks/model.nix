{
  pkgs,
  nix-visual-editor,
  flakeFile,
}:

pkgs.runCommand "nve-model-check"
  {
    nativeBuildInputs = [
      nix-visual-editor
      pkgs.python3
    ];
  }
  ''
    set -euo pipefail
    cp ${flakeFile} flake.nix
    nix-visual-editor model flake.nix > model.json
    python3 ${./check_model.py} model.json
    mkdir -p $out
  ''
