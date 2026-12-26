{
  pkgs,
  nixVisualEditor,
  repo,
}:

pkgs.runCommand "nve-ui-smoke"
  {
    nativeBuildInputs = [
      nixVisualEditor
      pkgs.xvfb-run
    ];
  }
  ''
    set -euo pipefail
    mkdir work
    cp -r ${repo}/. work/
    chmod -R u+w work
    export HOME="$(mktemp -d)"
    export XDG_RUNTIME_DIR="$(mktemp -d)"
    export XDG_CACHE_HOME="$(mktemp -d)"
    xvfb-run -a nix-visual-editor --smoke work
    mkdir -p $out
  ''
