{
  lib,
  pkgs,
  nixpkgs,
  module,
  package,
}:

let
  markedPackage = pkgs.writeText "nve-module-check-package" "module check";

  enabledEval = nixpkgs.lib.nixosSystem {
    system = "x86_64-linux";
    modules = [
      module
      {
        programs.nix-visual-editor.enable = true;
        programs.nix-visual-editor.package = markedPackage;
      }
    ];
  };

  disabledEval = nixpkgs.lib.nixosSystem {
    system = "x86_64-linux";
    modules = [ module ];
  };

  enabledHasPackage = builtins.elem markedPackage.outPath (
    map (pkg: pkg.outPath or "") enabledEval.config.environment.systemPackages
  );

  disabledFlag = disabledEval.config.programs.nix-visual-editor.enable;
  defaultPackageName = enabledEval.config.programs.nix-visual-editor.package.name or "";
in
pkgs.runCommand "nve-module-eval-check" { } (
  if enabledHasPackage && !disabledFlag && defaultPackageName == markedPackage.name then
    "mkdir -p $out"
  else
    throw "nve module evaluation check failed: enabledHasPackage=${toString enabledHasPackage}, disabledFlag=${toString disabledFlag}, packageName=${defaultPackageName}"
)
