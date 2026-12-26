{
  lib,
  pkgs,
  nixpkgs,
}:

let
  catalog = builtins.fromJSON (builtins.readFile ../../catalogs/part1.json);
  libTypes = builtins.attrNames nixpkgs.legacyPackages.x86_64-linux.lib.types;
  builtinNames = builtins.attrNames builtins;
  unknownTypes = builtins.filter (name: !(builtins.elem name libTypes)) catalog.lib_types;
  unknownBuiltins = builtins.filter (name: !(builtins.elem name builtinNames)) catalog.builtins;
  sourceOk = builtins.match ".*cdaea047fcab9e534ffff5011e32872ec500665d.*" catalog.source != null;
  errors =
    (if unknownTypes == [ ] then [ ] else [ "unknown lib.types: ${lib.concatStringsSep ", " unknownTypes}" ])
    ++ (if unknownBuiltins == [ ] then [ ] else [ "unknown builtins: ${lib.concatStringsSep ", " unknownBuiltins}" ])
    ++ (if sourceOk then [ ] else [ "catalog source missing pinned nixpkgs revision" ]);
in
pkgs.runCommand "nve-catalog-check" { } (
  if errors == [ ] then
    ''
      mkdir -p $out
    ''
  else
    throw (lib.concatStringsSep "; " errors)
)
