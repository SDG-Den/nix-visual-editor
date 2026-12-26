{ config, lib, pkgs, ... }:

{
  options.programs.nix-visual-editor = {
    enable = lib.mkEnableOption "Nix Visual Editor";
    package = lib.mkOption {
      type = lib.types.package;
      default = pkgs.callPackage ../package.nix { };
      description = "Nix Visual Editor package to install";
    };
  };

  config = lib.mkIf config.programs.nix-visual-editor.enable {
    environment.systemPackages = [ config.programs.nix-visual-editor.package ];
  };
}
