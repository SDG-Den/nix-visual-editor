# flake-parts

Scope: flake-parts module-based flake authoring library and its options. Source: flake.parts documentation, "Getting Started", "Options", "Module arguments", "System", "Cheat sheet".

## Entry point and module model

### `flake-parts.lib.mkFlake`

> v1: expression graph node with an `inputs` argument pin and module body, returning the flake output container.

> v2: expression graph call node for the flake-parts entry wrapper with a statically known `inputs` pin and module body; processed flake outputs are optional derived values with provenance and state.

- Form: `flake-parts.lib.mkFlake { inherit inputs; } module`.
- `module`: a module or list of modules; may be an attribute set or a function.
- Returns the flake output attribute set, after processing.
- Visual: entry wrapper node with `inputs` argument and top-level module body; badge marking flake-parts flakes.

### Top-level module arguments

> v1: function node parameter pins with scope links for recognized module arguments.

> v2: function node parameter rows from syntax in recognized flake-parts module context, with module arguments scoped separately from lexical bindings.

- General module system arguments: `config`, `options`, `lib`.
- flake-parts additions: `inputs`, `getSystem`, `moduleWithSystem`, `withSystem`.
- Only explicitly named function arguments are passed (`builtins.functionArgs` rule).
- `inputs` exposes flake inputs to top-level modules.
- Visual: module header chips for recognized arguments; unknown argument warning; ellipsis suggestion.

### Top-level module structure

> v1: top-level container with schema-backed panels for `imports`, `options`/`config`, `flake`, `perSystem`, and `systems`.

> v2: literal attrset container with generic structural rows; schema-backed field hints require a known pinned flake-parts catalog version and otherwise fall back to generic rows.

- `imports`: list of flake-parts modules or external flake modules.
- `options` and `config`: declare and set custom flake-parts options.
- `flake`: raw or structured flake output attributes.
- `perSystem`: per-system module function.
- `systems`: list of systems enumerated into perSystem and transposed outputs.
- Visual: split view with `flake` and `perSystem` panes; imports list; systems chip list; custom options inspector.

## Core options

### `flake`

> v1: schema-backed container for flake output attributes with raw text fallback for unknown entries.

> v2: flake-parts option and output catalog entries are read-only library or project semantic views, not source containers; literal config fields remain source rows with generic fallback.

- Type: open submodule of lazy attribute set of raw values.
- Any flake output attribute can be set here.
- Structured submodules exist for standard outputs to enable merging.
- Common suboptions: `flake.packages`, `flake.apps`, `flake.checks`, `flake.devShells`, `flake.formatter`, `flake.legacyPackages`, `flake.nixosConfigurations`, `flake.nixosModules`, `flake.overlays`.
- Visual: schema tree for standard flake attributes plus raw attribute fallback.

### `flake.packages` and `flake.apps` and related

> v1: schema-backed containers and leaf panels for each output shape, with a system matrix and overlay expression nodes.

> v2: standard output shapes and per-system matrices are project semantic or catalog views, while source values stay expression nodes; schemas require a pinned catalog version and fall back to generic rows.

- Shapes mirror standard flake outputs: `<attribute>.<system>.<name>`.
- `apps` submodule fields: `type` (default `"app"`), `program`, `meta`.
- `formatter` map: `<system>` to package or null.
- `overlays`: attribute set of overlay functions, not merged automatically; composition order is significant.
- Visual: per-output editors with system matrix; app definition form with program field and meta table; overlay editor with `final: prev:` template.

### `perSystem`

> v1: per-system module container with function parameter pins, system selector, and transposition edges to flake outputs.

> v2: module function node whose body may be a container or expression; per-system outputs are read-only catalog or derived views, and transposition relationships are semantic mapping edges, not containment edges.

- Type: module; function from system context to flake-like attributes without the `<system>` level.
- Module arguments available: `pkgs` (default `inputs.nixpkgs.legacyPackages.${system}`), `inputs'` (system-selected inputs), `self'` (system-selected outputs), `system`, `config`, `options`, `lib`, `allModuleArgs`.
- `perSystem.packages`, `perSystem.apps`, `perSystem.checks`, `perSystem.devShells`, `perSystem.formatter`, `perSystem.legacyPackages`, `perSystem.debug` with shapes omitting `<system>`.
- `pkgs` can be overridden via `_module.args.pkgs`.
- Argument matching note: only named parameters receive module arguments; use `config.allModuleArgs` for the complete set.
- Visual: system selector preview; per-system module header with available argument chips; `self'` and `inputs'` resolution hints; `pkgs` source indicator.

### `systems`

> v1: list field panel with system search choices feeding the per-system matrix.

> v2: list expression node with semantic order; system suggestions come from known catalogs or raw fallback, and the per-system matrix is a derived semantic view with provenance and state.

- Type: list of system strings.
- Determines values enumerated into transposed flake outputs and evaluated per-system modules.
- Visual: system list editor with common platform suggestions; matrix coverage warning for perSystem outputs.

### `perInput`

> v1: expression graph function node whose result feeds scope links for each flake input namespace.

> v2: function node from syntax with parameter rows; per-input transforms and namespace merges are expression semantics, not file overview edges.

- Function `system: inputFlake: attributeSet` that preprocesses each input before it appears in `inputs'`.
- Used for `inputs'` and `self'`; returned attributes are merged into one namespace per input.
- Visual: per-input transform chain view; namespace pollution warning when many attributes are added.

### `transposition`

> v1: schema-backed mapping edges from `perSystem` containers to flake output containers, with an `adHoc` badge.

> v2: transposition relationships are semantic mapping edges in the project semantic view, not containment edges; schema details require a known pinned catalog version and fall back to generic rows.

- Defines transposed outputs between `perSystem.<name>` and `flake.<name>.<system>`.
- Suboption `adHoc`: adds stub `perSystem.<name>` option declaration without merging support.
- Visual: mapping diagram from perSystem to flake output; adHoc badge with warning that option is undocumented and unmergeable.

### `processedFlake`

> v1: read-only schema-backed panel showing the external flake output alongside the internal `flake` container.

> v2: optional derived value with provenance and state, not a source panel, linking to contributing source anchors where known.

- Read-only final flake output returned by `mkFlake`.
- `flake` is the internal representation usable across modules; `processedFlake` is external and may drop or transform attributes for tools such as `nix flake check`.
- Visual: internal versus external output diff; touchup module indicator when processing is active.

### `debug`

> v1: leaf field panel with a debug toggle, `allSystems` browser, and an impure badge on `currentSystem`.

> v2: debug toggle is a source field row; debug, allSystems, and currentSystem outputs are optional derived values with provenance and state, and currentSystem requires impure evaluation.

- When true, adds `debug`, `allSystems`, and `currentSystem` outputs with config, options, and extendModules data.
- `currentSystem` only available in impure mode.
- Visual: debug toggle; allSystems tree browser; impure badge on currentSystem.

## Module arguments and system scoping

### `withSystem`

> v1: system scope node around an expression graph body with a system string search field and perSystem scope links.

> v2: expression graph call or scope node with a system reference field whose suggestions use known catalogs or raw input, and per-system scope values remain derived with state.

- Form: `withSystem "x86_64-linux" (ctx@{ config, inputs', ... }: expression)`.
- Enters perSystem scope for a system from top-level code.
- Supports use in `flake.nixosConfigurations` and similar.
- Visual: system scope bracket around expression; perSystem args available inside; system string picker.

### `moduleWithSystem`

> v1: wrapper expression graph node expanding to a perSystem scope with a resolved package preview.

> v2: wrapper expression node whose perSystem package preview is an optional derived value with provenance and state.

- Wraps a perSystem-aware function for use in top-level outputs such as `flake.nixosModules`.
- Form: `moduleWithSystem (perSystem@{ config, ... }: module)`.
- Visual: wrapper node expanding to a perSystem context; resolved package preview.

### `getSystem`

> v1: expression graph lookup node with a system search field and a resolved config preview link.

> v2: expression graph lookup node whose config preview is an optional derived value with provenance and state.

- Function from system string to the `config` of that system's perSystem evaluation.
- Visual: lookup expression with system chip and resolved config preview.

## Ecosystem modules

- flake-parts modules from other flake inputs are imported through `imports`.
  > v1: file overview edges and schema-backed module entries for flake-parts modules imported from other inputs.
  > v2: module inclusion and file overview edges appear only for resolved external module source paths, with schema hints requiring a known pinned catalog version and generic fallback otherwise.
- Common module sources: `inputs.treefmt-nix.flakeModule`, `inputs.git-hooks-nix.flakeModule`, `inputs.wrappers.flakeModules.wrappers`, or exported `flakeModules.default`.
  > v1: search field choices from pinned flake inputs with file overview nodes for common module sources.
  > v2: suggestions come from known references in pinned flake inputs and resolve to external module references only when source paths resolve, with raw input fallback otherwise.
- Visual: module import picker showing provided options; conflict diagnostics between modules; option documentation view.

## Editor representation notes
- Model flake-parts files as modules with both standard module-system constructs and flake-specific options.
- Show the transposition between `perSystem` definitions and `flake.<name>.<system>` outputs.
- Keep the `flake` raw output tree and `perSystem` structured editors linked.
- Resolve `inputs'`, `self'`, `withSystem`, and `moduleWithSystem` to the corresponding perSystem values.
