{
  description = "Nix Visual Editor";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    {
      packages.x86_64-linux.default =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { };

      packages.x86_64-linux.nix-visual-editor =
        self.packages.x86_64-linux.default;

      apps.x86_64-linux.default = {
        type = "app";
        program =
          nixpkgs.legacyPackages.x86_64-linux.lib.getExe
            self.packages.x86_64-linux.default;
      };

      devShells.x86_64-linux.default =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/dev-shell.nix { };

      checks.x86_64-linux.package = self.packages.x86_64-linux.default;

      checks.x86_64-linux.model =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/model.nix {
          nix-visual-editor = self.packages.x86_64-linux.default;
          flakeFile = ./flake.nix;
        };

      checks.x86_64-linux.moduleEval =
        nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/module-eval.nix {
          inherit nixpkgs;
          module = ./nix/module.nix;
          package = self.packages.x86_64-linux.default;
        };

      checks.x86_64-linux.default =
        nixpkgs.legacyPackages.x86_64-linux.symlinkJoin {
          name = "nve-checks";
          paths = [
            self.checks.x86_64-linux.package
            self.checks.x86_64-linux.model
            self.checks.x86_64-linux.moduleEval
          ];
        };

      nixosModules.default = import ./nix/module.nix;
    };
}
