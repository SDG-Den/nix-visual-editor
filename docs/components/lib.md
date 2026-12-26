# Nixpkgs Library (`lib`)

Scope: Nixpkgs library functions commonly used in flakes and modules. Source: Nixpkgs manual, `lib` function categories. Availability and deprecations depend on the pinned Nixpkgs version.

## Access and layout

### Library set

> v1: Library attribute set shown as a search field catalog and expression graph reference node.

> v2: The library namespace is a read-only catalog or expression reference, not a source attrset container or leaf panel.

- Nixpkgs exposes `lib` as an attribute set.
- Flake usage: `inputs.nixpkgs.lib`, `pkgs.lib`, or a standalone `nixpkgs-lib` input.
- Common usage: `lib.` prefix, or `with lib;` to bring names into scope.
- Visual: grouped completion by category; `with lib;` scope awareness; doc popover with function signature and category.

## Function categories and components

### Trivial helpers (`lib.trivial`)

> v1: Expression graph call nodes for trivial helpers with signature hints from semantic enrichment.

> v2: Trivial helpers are expression call nodes with static call recognition and optional versioned catalog signature hints.

- `id`, `const`, `flip`, `pipe`, `pipe'`: basic function combinators.
  > v1: Expression graph function call nodes with signature help and search entries.
  > v2: Function combinators are expression call nodes with optional catalog signature previews.
- `warn`, `warnIf`, `throwIf`, `throwIfNot`, `assertMsg`, `assertOneOf`: assertions and warnings.
  > v1: Expression graph call nodes with inline warning or assertion badges.
  > v2: Assertions and warnings are expression call nodes with static warning or assertion indicators.
- `version`, `versionSuffix`: library version metadata.
  > v1: Expression graph value nodes displaying library version metadata.
  > v2: Library version metadata is a read-only catalog value linked to the pinned library version.
- Visual: function signature help; inline warning and assertion nodes.

### Strings (`lib.strings`)

> v1: Expression graph call nodes with string transformation previews and catalog search entries.

> v2: String helpers are expression call nodes with optional derived previews and static or derived file links where available.

- `concatStringsSep`, `concatMapStringsSep`, `concatLines`, `concatStrings`: string building.
  > v1: Expression graph call nodes with string building preview hints.
  > v2: String building helpers are expression call nodes with optional derived string previews.
- `escapeShellArg`, `escapeShellArgs`, `escapeNixString`, `escapeRegex`, `escapeURL`, `escapeXML`, `escapeHTML`: escaping.
  > v1: Expression graph call nodes with escaped result preview.
  > v2: Escaping helpers are expression call nodes with optional derived escaped-result previews.
- `hasPrefix`, `hasSuffix`, `removePrefix`, `removeSuffix`, `splitString`, `stringToCharacters`, `toLower`, `toUpper`, `trim`: string manipulation.
  > v1: Expression graph call nodes with string manipulation preview.
  > v2: String manipulation helpers are expression call nodes with optional derived result previews.
- `makeBinPath`, `makeLibraryPath`, `makeSearchPath`: path list construction.
  > v1: Expression graph call nodes with path list preview.
  > v2: Path list construction helpers are expression call nodes with optional derived path previews.
- `optionalString`, `mapStringsSep`: conditional and mapped string building.
  > v1: Expression graph conditional or mapped string call nodes.
  > v2: Conditional and mapped string helpers are expression call nodes with static wrapper structure.
- `fileContents`, `readFile`, `importJSON`, `importTOML`: file and serialization helpers.
  > v1: Expression graph call nodes with file reference links from semantic enrichment.
  > v2: File and serialization helpers are expression call nodes with optional static or derived file links that carry states.
- Visual: string transformation previews; path list preview; escape result preview.

### Lists (`lib.lists`)

> v1: Expression graph call nodes with list pipeline previews and catalog search entries.

> v2: List helpers are expression call nodes with optional derived pipeline previews from versioned catalog metadata.

- `optionals`, `optional`, `forEach`, `imap0`, `imap1`, `range`, `replicate`: list construction.
  > v1: Expression graph list construction call nodes with result preview.
  > v2: List construction helpers are expression call nodes with optional derived result previews.
- `foldl`, `foldr`, `foldl'`: folds.
  > v1: Expression graph fold call nodes with accumulator preview.
  > v2: Fold helpers are expression call nodes with optional derived accumulator previews.
- `flatten`, `unique`, `partition`, `groupBy`, `sort`, `naturalSort`, `reverseList`: reshaping.
  > v1: Expression graph reshaping call nodes with list result preview.
  > v2: Reshaping helpers are expression call nodes with optional derived result previews.
- `subtractLists`, `intersectLists`, `zipListsWith`, `crossLists`: set-like list operations.
  > v1: Expression graph set-like list operation nodes with result preview.
  > v2: Set-like list operations are expression call nodes with optional derived result previews.
- `take`, `drop`, `last`, `init`, `length`: list access.
  > v1: Expression graph list access call nodes with index field.
  > v2: List access helpers are expression call nodes with optional index and result previews.
- Visual: list pipeline preview; order and uniqueness indicators.

### Attribute sets (`lib.attrsets`)

> v1: Expression graph call nodes with attrs table transformation previews and search entries.

> v2: Attribute set helpers are expression call nodes with optional derived table previews, and `optionalAttrs` attaches a container child only for a literal attrset.

- `attrByPath`, `getAttrFromPath`, `hasAttrByPath`, `setAttrByPath`: nested attribute paths.
  > v1: Expression graph call nodes with nested attribute path references.
  > v2: Nested attribute path helpers are expression call nodes with static path argument references.
- `attrNames`, `attrValues`, `filterAttrs`, `mapAttrs`, `mapAttrs'`, `mapAttrsToList`, `mapAttrsRecursive`: mapping and filtering.
  > v1: Expression graph mapping and filtering nodes with attrs table preview.
  > v2: Mapping and filtering helpers are expression call nodes with optional derived attrs table previews.
- `genAttrs`: generate set from name list.
  > v1: Expression graph call node with name list input and generated attrs preview.
  > v2: `genAttrs` is an expression call node with a name list input and optional derived generated attrs preview.
- `listToAttrs`, `nameValuePair`: set construction.
  > v1: Expression graph set construction nodes with key collision warnings.
  > v2: Set construction helpers are expression call nodes with static key-collision analysis where known.
- `optionalAttrs`, `recursiveUpdate`, `recursiveUpdateUntil`, `mergeAttrsList`, `zipAttrsWith`, `collect`: merging and collecting.
  > v1: Expression graph merge and collect nodes with recursive update preview.
  > v2: Merging and collecting helpers are expression call nodes with optional derived update previews, and `optionalAttrs` attaches a container child only for a literal attrset.
- Visual: attribute set table transformations; recursive update preview; key collision warnings.

### Fixed points (`lib.fixedPoints`)

> v1: Expression graph fixed-point and extension chain nodes with semantic resolution hints.

> v2: Fixed-point helpers are expression call nodes and graph nodes marked as fixed points or recursion constructs.

- `fix`, `extends`, `makeExtensible`, `composeExtensions`, `composeManyExtensions`: recursive extension and overlay composition.
  > v1: Expression graph extension chain nodes showing final versus previous values.
  > v2: Recursive extension and overlay composition helpers are expression call nodes with optional derived final-versus-previous previews.
- Visual: extension chain diagram; final versus previous value preview.

### Modules and options (`lib.modules`, `lib.options`)

> v1: Expression graph call nodes and leaf panels with module option metadata from schema catalogs.

> v2: Module helper calls are expression call nodes with actual arguments, and compatibility helpers are modeled by actual semantics.

- `mkOption`, `mkEnableOption`, `mkPackageOption`: option declaration.
  > v1: Leaf field panel option declarations with schema driven metadata.
  > v2: `mkOption`, `mkEnableOption`, and `mkPackageOption` are expression call nodes with their actual arguments and optional schema metadata, not option value toggles.
- `mkIf`, `mkMerge`, `mkDefault`, `mkForce`, `mkOverride`, `mkOrder`, `mkBefore`, `mkAfter`, `mkOptionDefault`: definition combinators.
  > v1: Expression graph wrapper nodes with priority and ordering chips.
  > v2: Definition combinators are expression wrapper nodes with optional priority and ordering metadata.
- `mkRenamedOptionModule`, `mkRemovedOptionModule`, `mkAliasOptionModule`, `mkAliasDefinitions`: compatibility modules.
  > v1: Expression graph compatibility nodes with migration banners and path links.
  > v2: Compatibility helpers follow actual semantics, linking renamed or aliased paths and showing removed options without a destination path.
- `literalExpression`, `literalMD`: documentation literal helpers.
  > v1: Expression graph documentation literal nodes with raw text preview.
  > v2: Documentation literal helpers are expression call nodes or option metadata with raw text preview.
- `evalModules`, `submoduleWith`: evaluation entry for module systems.
  > v1: Expression graph module evaluation call nodes with semantic option results.
  > v2: Module evaluation entry calls are expression call nodes, and evaluation results belong to the project semantic view as optional derived values.
- Visual: module-aware completion; option metadata popovers; priority and ordering badges.

### Generators (`lib.generators`)

> v1: Expression graph call nodes with generated file preview and target format hints.

> v2: Generator helpers are expression call nodes with optional derived output previews and versioned format metadata.

- `toINI`, `toJSON`, `toPrettyJSON`, `toYAML`, `toTOML`, `toLua`, `toKeyValue`, `mkLuaInline`: configuration file generation.
  > v1: Expression graph generator call nodes with syntax highlighted output preview.
  > v2: Generator helpers are expression call nodes with optional derived format previews and syntax highlighting.
- Visual: generator output preview with target format and escaping; inline language highlighting for Lua and JSON.

### Versions (`lib.versions`)

> v1: Expression graph call nodes with version comparison preview chips.

> v2: Version helpers are expression call nodes with optional derived comparison previews.

- `versionOlder`, `versionAtLeast`, `splitVersion`, `compareVersions`: version comparison.
  > v1: Expression graph version call nodes with comparison result preview.
  > v2: Version comparison helpers are expression call nodes with optional derived comparison results.
- Visual: version comparison preview; version badge formatting.

### Systems and platforms (`lib.systems`, `lib.platforms`)

> v1: Expression graph reference nodes and search field choices for platform and system values.

> v2: Platform and system values are suggestions from versioned catalog data, and system helpers are expression call nodes.

- `lib.platforms.*`: platform lists such as `all`, `linux`, `darwin`, `unix`, `x86`, `aarch64` where available.
  > v1: Search field choices and expression graph reference nodes for platform lists.
  > v2: `lib.platforms` entries are read-only catalog reference suggestions, not closed enumerations.
- `lib.systems.*`: system elaboration and cross-compilation helpers.
  > v1: Expression graph call nodes for system elaboration with cross-compilation hints.
  > v2: `lib.systems` helpers are expression call nodes with optional derived system elaboration metadata.
- Visual: platform picker; system list chips; cross-compilation indicator.

### Sources and filesets (`lib.sources`, `lib.fileset`)

> v1: Expression graph call nodes and file overview links for source filtering and filesets.

> v2: Source helpers are expression call nodes, and file links are optional static or derived path data with states.

- `cleanSource`, `cleanSourceWith`, `sourceByRegex`, `sourceFilesBySuffices`: source filtering.
  > v1: Expression graph call nodes with file overview links and source filtering preview.
  > v2: Source filtering helpers are expression call nodes with optional static or derived file overview links that carry states.
- `lib.fileset.union`, `lib.fileset.intersection`, `lib.fileset.difference`, `lib.fileset.fileFilter`, `lib.fileset.fromSource`, `lib.fileset.toSource`: fileset algebra.
  > v1: Expression graph nodes with fileset composition diagram preview.
  > v2: Fileset algebra helpers are expression call nodes with optional derived composition previews.
- Visual: source tree preview showing included and excluded files; fileset composition diagram.

### Meta, licenses, maintainers (`lib.meta`, `lib.licenses`, `lib.maintainers`)

> v1: Leaf field panels and search fields populated from library metadata catalogs.

> v2: Package path helpers are expression call nodes, and license and maintainer pickers are versioned catalog data.

- `getExe`, `getExe'`, `getBin`, `getOutput`: package path helpers.
  > v1: Expression graph package path call nodes with executable preview.
  > v2: Package path helpers are expression call nodes with optional derived executable path previews.
- License and maintainer attribute sets for `meta` fields.
  > v1: Leaf field panel search fields with catalog autocomplete for licenses and maintainers.
  > v2: License and maintainer attribute sets are read-only versioned catalog data used by optional picker fields.
- Visual: package executable picker; license and maintainer autocomplete with docs.

### Customisation (`lib.customisation`)

> v1: Expression graph call nodes with override chain and package argument source previews.

> v2: Customisation helpers are expression call nodes with optional derived override chain and package argument source previews.

- `makeOverridable`, `callPackageWith`, `callPackagesWith`, `overrideExisting`: package set composition.
  > v1: Expression graph override chain nodes with package argument source attribution.
  > v2: Package set composition helpers are expression call nodes with optional derived override chain metadata.
- Visual: override chain visualization; package argument source attribution.

## Editor representation notes
- Index library functions with category, signature, deprecation status, and version availability.
- Resolve `with lib;` names to the library catalog.
- Offer structured forms for high-frequency functions such as `mkOption`, `mkIf`, `toJSON`, and `concatStringsSep`.
- Distinguish Nixpkgs `lib` from Nix language builtins and from external libraries.
