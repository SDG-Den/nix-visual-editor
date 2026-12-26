{
  pkgs,
  nixVisualEditor,
  repo,
}:

pkgs.runCommand "nve-model-check"
  {
    nativeBuildInputs = [
      nixVisualEditor
      pkgs.python3
    ];
  }
  ''
    set -euo pipefail
    mkdir work
    cp -r ${repo}/. work/
    chmod -R u+w work
    cd work

    nve-cli model flake.nix > flake.json
    nve-cli model nix/module.nix > module.json
    nve-cli model package.nix > package.json
    nve-cli model nix/dev-shell.nix > dev-shell.json
    nve-cli overview > overview.json
    nve-cli lock > lock.json

    python3 ${./check_model.py} .
    mkdir -p $out
  ''
