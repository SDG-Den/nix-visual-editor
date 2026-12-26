{
  lib,
  pkgs,
  nixpkgs,
  module,
}:

let
  markedPackage = pkgs.writeText "nve-module-check-package" "module check";

  enabledEval = nixpkgs.lib.nixosSystem {
    system = "x86_64-linux";
    modules = [
      module
      {
        system.stateVersion = "25.11";
        programs.nix-visual-editor.enable = true;
        programs.nix-visual-editor.package = markedPackage;
      }
    ];
  };

  disabledEval = nixpkgs.lib.nixosSystem {
    system = "x86_64-linux";
    modules = [
      module
      {
        system.stateVersion = "25.11";
      }
    ];
  };

  enabledHasPackage = builtins.elem markedPackage enabledEval.config.environment.systemPackages;
  disabledFlag = disabledEval.config.programs.nix-visual-editor.enable;
  enabledFlag = enabledEval.config.programs.nix-visual-editor.enable;
  packageMatches = enabledEval.config.programs.nix-visual-editor.package.outPath == markedPackage.outPath;
in
pkgs.runCommand "nve-module-eval-check" { } (
  if enabledHasPackage && enabledFlag && !disabledFlag && packageMatches then
    ''
      mkdir -p $out
    ''
  else
    throw "nve module evaluation check failed: enabledHasPackage=${toString enabledHasPackage}, enabledFlag=${toString enabledFlag}, disabledFlag=${toString disabledFlag}, packageMatches=${toString packageMatches}"
)
