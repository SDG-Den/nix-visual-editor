{
  pkgs,
  nixpkgs,
  nvePackage,
  repo,
}:

let
  model = pkgs.callPackage ./model.nix {
    nixVisualEditor = nvePackage;
    inherit repo;
  };

  moduleEval = pkgs.callPackage ./module-eval.nix {
    inherit nixpkgs;
    module = ../../nix/module.nix;
  };

  uiSmoke = pkgs.callPackage ./ui-smoke.nix {
    nixVisualEditor = nvePackage;
    inherit repo;
  };

  catalog = pkgs.callPackage ./catalog.nix {
    inherit nixpkgs;
  };

  vmInstall = pkgs.callPackage ./vm-install.nix {
    inherit nixpkgs;
    module = ../../nix/module.nix;
  };
in
pkgs.symlinkJoin {
  name = "nve-checks";
  paths = [
    nvePackage
    model
    moduleEval
    uiSmoke
    catalog
    vmInstall
  ];
}
