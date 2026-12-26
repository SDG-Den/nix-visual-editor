# nix-wrapper-modules (wrapper-modules)

Scope: module-system library for wrapping packages with configuration into portable derivations, plus its module catalog and flake-parts integration. Source: nix-wrapper-modules documentation and flake outputs. Also referred to as wrapper-modules.

## Flake outputs

- `lib`: core library, internally called `wlib`; exposes `evalModule`, `evalPackage`, `wrapPackage`, `getInstallModule`, module catalog, and types.
  > v1: schema-backed leaf panel listing core library entries with semantic enrichment and search.
  > v2: read-only library namespace view from the pinned wrapper-modules input, not a source container or leaf panel.
- `wrappers`: partially evaluated forms of modules in `wrapperModules` with `.wrap`, `.apply`, `.eval`, `.extendModules` available directly.
  > v1: schema-backed leaf panel listing partial wrapper module entries with extension actions.
  > v2: read-only catalog view of partially evaluated wrapper entries, with actions resolving to source anchors or pinned catalog entries.
- `wrapperModules`: importable module forms of the wrapper modules.
  > v1: schema-backed leaf panel indexing importable wrapper module entries.
  > v2: read-only catalog entries or pinned external module references, not local source containers.
- `flakeModules.wrappers` and `flakeModules.default`: flake-parts integration modules.
  > v1: schema-backed flake-parts module panel linking imports to wrapper option sets.
  > v2: external flake-parts module references imported via `imports`, with schema hints requiring a known pinned catalog version and generic fallback otherwise.
- `nixosModules`, `homeModules`, `hjemModules`: install modules generated per wrapper module.
  > v1: file overview output nodes linking generated install modules to host module targets.
  > v2: derived read-only flake outputs, not file overview nodes; generated install modules and host option paths are excluded from file overview.
- `templates`: flake templates for wrapper modules and flake-parts usage.
  > v1: file overview nodes with edges to template source files.
  > v2: file overview nodes for template source files with edges to their actual source paths.
- `devShells`, `formatter`: development helpers.
  > v1: expression graph output nodes with raw text fallback for development helpers.
  > v2: derived flake outputs and action entries, not file overview nodes or source containers, with provenance and state.
- Visual: flake output explorer with wrapper outputs distinguished from module catalog.

## Core library API

### `lib.evalModule`

> v1: expression graph evaluation node with schema-backed previews of `config` and `options`.

> v2: expression graph call node; config and options previews are optional evaluation-derived values with provenance and state.

- Evaluates a wrapper module through the module system.
- Returns an evaluation result with `config` and `options`.
- Typical use: create reusable wrapper modules with declared options.
- Visual: module evaluation node; result `config.wrapper` preview; `pkgs` requirement indicator.

### `lib.evalPackage`

> v1: expression graph call node returning a wrapped package preview.

> v2: expression graph call node; wrapped package preview is an optional evaluation-derived value with provenance and state.

- Alias for `evalModule` that returns the final wrapped package directly.
- Visual: one-step wrapper builder; result package preview.

### `lib.wrapPackage`

> v1: expression graph call node with a default module preset and generated package output preview.

> v2: expression graph call node; generated package output is an optional evaluation-derived value with provenance and state.

- Evaluates a module and returns the wrapped package; pre-imports `wlib.modules.default`.
- Convenient for ad hoc wrappers inside other configurations.
- Visual: ad hoc wrapper form with default module preset; generated package output.

### `lib.getInstallModule`

> v1: expression graph call node with an install target matrix and generated option path preview.

> v2: expression graph call node with `name` and `value` arguments only, not an install target matrix; generated option path preview is an optional derived value.

- Creates an importable module that exposes a wrapper module as a host-module-system option and installs the package.
- Arguments: `name`, `value`.
- Visual: install target matrix for NixOS, Home Manager, and nix-darwin; generated option path preview.

### `lib.wrapperModules`

> v1: schema-backed catalog panel with a search field for wrapper module entries.

> v2: read-only catalog view of wrapper module entries from the pinned input, not a source container or leaf panel.

- Catalog of pre-built wrapper modules for common programs.
- Visual: browsable catalog grouped by category and program; module detail view with options and examples.

## Core options (`wlib` core)

### Base package and package set

> v1: schema-backed option panel for the base package and package set.

> v2: schema-backed option panel requires a known pinned catalog version and falls back to generic rows.

- `package`: base package to wrap; overrides applied through `overrides`.
  > v1: package search field with a link to the `overrides` list.
  > v2: source field row with package reference suggestions from a known catalog or raw expression fallback.
- `pkgs`: Nixpkgs package set; required before accessing `.wrapper` directly or indirectly.
  > v1: pkgs source search field with a missing-pkgs error state on the wrapper preview.
  > v2: source field row referencing a package set; the missing-pkgs wrapper preview is an optional derived state.
- Visual: package picker; pkgs source badge; missing-pkgs error on wrapper preview.

### Final results and extension functions

> v1: schema-backed panel for the final wrapper result and extension function chain.

> v2: schema-backed option panel requires a known pinned catalog version and falls back to generic rows.

- `wrapper`: read-only final wrapped package; supports `.eval`, `.apply`, `.wrap`, `.extendModules` on result.
  > v1: read-only leaf field panel linking to extension actions and result preview.
  > v2: read-only derived value with provenance and state, with extension actions targeting source anchors.
- `wrap`, `apply`, `eval`, `extendModules`: functions to extend configuration with additional modules.
  > v1: expression graph extension chain nodes for configuration updates.
  > v2: expression graph references and extension actions; derived config or package results carry provenance and state.
- `wrap` returns updated package; `apply` returns updated config; `eval` returns raw module evaluation result.
- Visual: interactive extension chain builder; each step shows merged config diff; result package preview.

### Output and path controls

> v1: schema-backed panel for output and path fields with a path diagram preview.

> v2: schema-backed option panel requires a known pinned catalog version and falls back to generic rows.

- `binDir`: directory under output for wrapped binary; default `"bin"`.
  > v1: leaf field panel with default `"bin"` and raw text fallback.
  > v2: leaf field row with string default `bin` and raw text fallback.
- `binName`: output binary name; default derived from package.
  > v1: leaf field panel with default derived from the package.
  > v2: leaf field row whose default is derived from the package, with raw text fallback.
- `exePath`: relative executable path to wrap, default derived from `lib.getExe`.
  > v1: path search field with `lib.getExe` default and file overview link.
  > v2: path field row with file picker or raw path; the lib.getExe default is a derived value with state.
- `wrapperPaths.input`: read-only input executable path.
  > v1: read-only path field panel showing the input executable path.
  > v2: read-only derived path value with provenance and state.
- `wrapperPaths.placeholder`: read-only output path placeholder.
  > v1: read-only path field panel showing the output path placeholder.
  > v2: read-only derived path placeholder with provenance and state.
- `wrapperPaths.relDir`, `wrapperPaths.relPath`: relative output paths.
  > v1: read-only path field panel for relative output paths.
  > v2: read-only derived relative path values with provenance and state.
- `outputName`: derivation output name; default `"out"`.
  > v1: leaf field panel with default `"out"`.
  > v2: leaf field row with string default `out`; output names remain open values, not a closed enumeration.
- `outputs`: list of outputs symlinked into final package; `outputName` first.
  > v1: list field panel with `outputName` first and search choices.
  > v2: list field row with semantic order and outputName first as a schema rule; output names remain open with raw input fallback.
- Visual: path diagram from input executable to output executable; output name and output list controls; placeholder preview.

### Overrides

> v1: schema-backed ordered override stack with dependency edges between specs.

> v2: schema-backed ordered override spec nodes with dependency edges, requiring a known pinned catalog version and falling back to generic rows.

- `overrides`: ordered list of override specs.
  > v1: ordered stack panel of override spec nodes with before/after dependency edges.
  > v2: schema-backed ordered override spec list whose before and after dependencies are DAG nodes and edges, not plain unordered attributes.
- Spec fields: `data`, `type` (`override`, `overrideAttrs`, or null for direct package function), `name`, `before`, `after`.
- Applied in dependency order; can be targeted by name.
- Visual: ordered override stack with before/after dependency edges; type selector; preview of package arguments.

### Build command and builder

> v1: schema-backed build command DAG editor with builder function mode selector.

> v2: schema-backed build command DAG editor requiring a known pinned catalog version and falling back to generic rows.

- `buildCommand`: attribute set of build command specs with `data` string and optional `before`/`after`; sorted by DAG.
  > v1: DAG editor node of build command specs with before/after dependency edges.
  > v2: schema-backed DAG of build command specs with explicit before and after edges and dependency validation.
- `builderFunction`: controls how build command becomes derivation builder; can return command string, derivation-args function, or functor with `mkDerivation`.
  > v1: expression graph node with a builder mode selector and raw text fallback.
  > v2: expression field row with a schema-backed builder mode selector or raw fallback, with builder results as optional derived values.
- `drv`: extra derivation attributes; cannot override `buildCommand`, `passthru`, or `outputs`.
  > v1: raw derivation attribute preview panel for extra derivation fields.
  > v2: generic or schema-backed derivation attribute rows with raw fallback and reserved key validation.
- Visual: build command DAG editor; preset phases from default module; builder function mode selector; raw derivation attribute preview.

### Passthru and metadata

> v1: schema-backed panel for passthru entries and metadata fields.

> v2: schema-backed option panel requires a known pinned catalog version and falls back to generic rows.

- `passthru`: extra derivation attributes exposed on result; lazily evaluated; `configuration` key reserved.
  > v1: table panel of passthru attributes with raw text fallback.
  > v2: table or map view of passthru attributes using generic rows and raw fallback, with previews as derived values with state.
- `meta.description`: description string or `{ pre; post; }` form.
  > v1: leaf field panel supporting string or `pre`/`post` form.
  > v2: leaf field row supporting string or pre/post form from a pinned schema, with raw fallback.
- `meta.maintainers`: list of maintainer records with email, github, githubId, matrix, name.
  > v1: list field panel of maintainer record forms.
  > v2: list field row of maintainer record forms, with suggestions from known catalogs or raw input.
- `meta.platforms`: supported platforms; default `lib.platforms.all`.
  > v1: list field panel with platform search choices and `lib.platforms.all` default.
  > v2: list field row with system suggestions from known catalogs or raw fallback, and lib.platforms.all as a derived reference default.
- Visual: passthru table; metadata form; maintainer records; platform picker.

### Install module submodule

> v1: schema-backed submodule panel with tabbed install targets and generated option path.

> v2: schema-backed submodule panel requiring a known pinned catalog version and falling back to generic rows; install.modules is an open map of host classes, not fixed tabs.

- `install.modules`: attribute set of host module system class (`nixos`, `home`, `darwin`, and others) to module.
  > v1: tabbed schema-backed panel mapping host module classes to module fields.
  > v2: open map of host class names to module fields or expression values, not fixed tabs, with raw fallback for unknown classes.
- `install.unspecified`: module used when target module evaluation has no class.
  > v1: schema-backed module field for evaluations without a class.
  > v2: module field row, not a generated install target, with schema hints only when a pinned catalog version is known.
- `install.generic`: extra module available to all classes.
  > v1: schema-backed module field available to all install classes.
  > v2: module field row, not a generated install target, with schema hints only when a pinned catalog version is known.
- `install.optionLocation`: option path where wrapper submodule is exposed; default set by flake-parts module or `getInstallModule`.
  > v1: option path search field with default set by the integration module.
  > v2: option path reference field with known-catalog suggestions or raw input, and a default from the integration module.
- `install.getWrapperConfig`: read-only function returning wrapper config from a target config.
  > v1: read-only function node returning a wrapper config link from target config.
  > v2: read-only library function reference with a derived return description, not an editable field.
- `install.mkWrapperExtension`: helper returning module merge config for wrapper extensions.
  > v1: helper expression node template returning module merge config for extensions.
  > v2: helper expression or template node whose merge config output is derived with state.
- Visual: tabbed install targets; generated option path; extension helper template; class-aware module preview.

## Wrapper script modules

### `wlib.modules.default`

> v1: module container with a default badge and inherited schema-backed option panels.

> v2: pinned external module reference or catalog entry, not a local source container; inherited option schema requires a known pinned catalog version.

- Preset module including makeWrapper behavior, symlink script helpers, and stdenv phases.
- Visual: default badge on module imports; option list inherited from preset.

### `wlib.modules.makeWrapper`

> v1: module container with schema-backed panels for makeWrapper options.

> v2: pinned external module reference or catalog entry whose option schema requires a known pinned catalog version and otherwise falls back to generic rows.

- Module implementation of `pkgs.makeWrapper` options.
- Common options: `flags`, `flagSeparator`, `env`, `runShell`, `runtimePkgs`, `scripts`.
- Visual: flag and environment tables; separator field; runtime package list; shell snippet editor.

### `wlib.modules.symlinkScript`

> v1: module container with a launcher script expression node preview.

> v2: pinned external module reference or catalog entry whose launcher script preview is an optional derived value with state.

- Helper module for creating symlink-based launcher scripts.
- Visual: launcher script preview.

### `wlib.modules.stdenvPhases`

> v1: module container exposing stdenv phase fields under `config.drv`.

> v2: pinned external module reference or catalog entry whose exposed phase fields use schema hints or generic rows.

- Exposes stdenv build phases under `config.drv`.
- Visual: phase list and overrides view.

### Types and DAG helpers

> v1: schema-backed types and ordering helpers shown in the dependency editor.

> v2: catalog helper type descriptors and ordering schema entries, not source containers or editable leaf panels.

- `wlib.types.specWith`, `wlib.types.spec`: normalised spec type for ordered items.
  > v1: schema-backed ordered item type with a searchable type inspector entry.
  > v2: read-only catalog type descriptor used by schema-backed ordered item fields.
- `wlib.types.dagOf` (set form) and `wlib.types.dalOf` (list form): ordered collections sorted by DAG.
  > v1: DAG-ordered collection type driving dependency edges in the ordering editor.
  > v2: read-only catalog type descriptor defining DAG ordering metadata; reorder actions require dependency validation.
- `wlib.types.seriesOf`, `wlib.types.lazyAttrsRecursive`, `wlib.types.subWrapperModuleWith`.
  > v1: schema-backed helper types surfaced in the type inspector and search choices.
  > v2: read-only catalog helper type entries, not source containers.
- `wlib.dag.topoSort`: topological sort for DAG specs.
  > v1: expression graph helper node backing topological ordering of DAG specs.
  > v2: library function entry in the read-only catalog; only a call in source becomes an expression graph node.
- Visual: ordering and dependency editor; type inspector.

## Pre-built wrapper modules

- Access through `wlib.wrapperModules.<name>` or `wrappers.<name>`.
  > v1: schema-backed catalog panel entries reachable via scope links and search field.
  > v2: read-only catalog entries or pinned external module references, not source leaf panels.
- Example modules: `alacritty`, `tmux`, `wezterm`, `neovim`, `mpv`, `xplr`.
  > v1: semantic enrichment catalog entries grouped by program with search.
  > v2: read-only catalog entries grouped by category with suggestions and raw fallback for module references.
- Each module declares program-specific options: for example terminal settings, key bindings, plugins, extra configuration files.
  > v1: schema-backed leaf panels generated from module option declarations.
  > v2: pinned external module references whose program options render through generic rows or a matching pinned schema.
- Modules may import other wrapper modules.
  > v1: file overview edges between wrapper module sources.
  > v2: module inclusion and file overview edges appear only when module source paths resolve to real external files, otherwise as external references.
- Visual: program catalog; generated option forms from module declarations; config file content editors; plugin lists.

## Integration patterns

### Programmatic use

> v1: expression graph call examples with module import search fields and argument pins.

> v2: expression graph call examples with source argument rows and module imports as external module references or resolved source paths.

- `wrappers.lib.evalPackage { pkgs = ...; imports = [ wlib.wrapperModules.<name> ]; ... }`.
- `wrappers.wrappers.<name>.wrap { pkgs = ...; ... }`.
- `wrappers.lib.wrapPackage { inherit pkgs; package = pkgs.<name>; ... }`.
- Visual: usage template chooser; module import picker; package argument binding.

### Host module system integration

> v1: file overview and schema-backed links from install modules to host option paths.

> v2: getInstallModule uses name and value arguments only; host option paths are semantic references, not file overview edges or generated install modules.

- Import `wrappers.lib.getInstallModule { name = "..."; value = wrappers.lib.wrapperModules.<name>; }`.
- Or use generated `nixosModules` / `homeModules` install modules.
- Configure under generated option path, for example `wrappers.<name>`.
- Visual: install target selector; option path editor; host module preview.

### flake-parts integration

> v1: schema-backed flake-parts panel with wrapper list, per-system inclusion matrix, and control type selector.

> v2: flake-parts schema panel requiring a known pinned catalog version, with per-system inclusion matrices depending on resolved systems, flake.wrapperModules as read-only derived module forms, and outputs as derived values.

- Import `wrappers.flakeModules.wrappers` in `imports`.
- Top-level option `flake.wrappers.<name>` configures and exports wrapper modules.
- `flake.wrapperModules` is read-only importable module forms derived from `flake.wrappers`.
- Per-system options: `perSystem.wrappers.pkgs`, `perSystem.wrappers.control_type` (`exclude` default or `build`), `perSystem.wrappers.packages` boolean map.
- Outputs: `packages.<system>.<name>` built according to control type; `nixosModules`, `homeModules` install forms available through `.install`.
- Visual: flake-parts panel with wrapper list; per-system build inclusion matrix; control type selector; package build preview.

## Editor representation notes
- Treat wrapper modules as module-system modules with a wrapper-specific core option layer.
- Visualise `.wrap`, `.apply`, `.eval`, and `.extendModules` as extension steps on one configuration.
- Show `overrides` and `buildCommand` as dependency-ordered specs rather than plain lists.
- Keep `flake.wrappers` (configurable) distinct from `flake.wrapperModules` (derived read-only).
- Expose the wrapper module catalog with per-program option forms.
