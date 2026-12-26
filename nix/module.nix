{
  config,
  lib,
  pkgs,
  ...
}:

{
  options = {
    programs.nix-visual-editor = {
      enable = lib.mkEnableOption "nix-visual-editor, a visual code editor for Nix";

      package = lib.mkOption {
        type = lib.types.package;
        default = pkgs.callPackage ../package.nix { };
        description = "The nix-visual-editor package to use.";
      };
    };
  };

  config = lib.mkIf config.programs.nix-visual-editor.enable {
    environment.systemPackages = [ config.programs.nix-visual-editor.package ];
  };
}
