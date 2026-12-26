{
  description = "Nix Visual Editor: a visual code editor for Nix";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    {
      packages.x86_64-linux = {
        default = nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { };
        nix-visual-editor = nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { };
      };

      apps.x86_64-linux.default = {
        type = "app";
        program = nixpkgs.legacyPackages.x86_64-linux.lib.getExe (
          nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { }
        );
      };

      devShells.x86_64-linux.default = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/dev-shell.nix {
        pkgs = nixpkgs.legacyPackages.x86_64-linux;
      };

      checks.x86_64-linux.default = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/default.nix {
        inherit nixpkgs;
        nvePackage = nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { };
        repo = ./.;
      };
      checks.x86_64-linux.package = nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { };
      checks.x86_64-linux.catalog = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/catalog.nix {
        inherit nixpkgs;
      };
      checks.x86_64-linux.model = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/model.nix {
        nixVisualEditor = nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { };
        repo = ./.;
      };
      checks.x86_64-linux.moduleEval = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/module-eval.nix {
        inherit nixpkgs;
        module = ./nix/module.nix;
      };
      checks.x86_64-linux.uiSmoke = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/ui-smoke.nix {
        nixVisualEditor = nixpkgs.legacyPackages.x86_64-linux.callPackage ./package.nix { };
        repo = ./.;
      };
      checks.x86_64-linux.vmInstall = nixpkgs.legacyPackages.x86_64-linux.callPackage ./nix/checks/vm-install.nix {
        inherit nixpkgs;
        module = ./nix/module.nix;
      };

      nixosModules.default = import ./nix/module.nix;
    };
}
