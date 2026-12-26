# Flake Outputs

Scope: standard flake output attributes, expected shapes, check rules, and legacy aliases. Source: Nix 2.36 Reference Manual, "Flake format", "nix flake check", "nix flake show".

## Output schema

The `outputs` function returns an attribute set. Arbitrary attributes are allowed; standard attributes get special handling from Nix commands.

### System-indexed outputs

> v1: Schema-aware output tree container grouped by system and output category.

> v2: Project semantic output tree grouped by system and output category, not a static source containment tree.

- Shape: `<attribute>.<system>...` where system is a platform string such as `x86_64-linux`.
- `packages.<system>.<name>`: derivations built by `nix build .#<name>`.
  > v1: Output node in the schema tree with a derivation preview.
  > v2: Semantic output node with provenance, state, and optional evaluated derivation preview.
- `legacyPackages.<system>`: nested attribute set of arbitrary values; `nix flake show --legacy` expands it; `builtins.readDir`-like package scanning used by nix-env.
  > v1: Output node in the schema tree with a lazy package set hint.
  > v2: Semantic output node with a lazy package set hint and provenance state.
- `apps.<system>.<name>`: app definitions consumed by `nix run .#<name>`; fields `type = "app"`, `program`; optional `meta`.
  > v1: Output node in the schema tree with app definition fields and preview.
  > v2: Semantic output node with app definition shape hints and evaluation provenance.
- `devShells.<system>.<name>`: derivations used by `nix develop .#<name>`.
  > v1: Output node in the schema tree with a derivation preview.
  > v2: Semantic output node with optional evaluated derivation preview and state.
- `checks.<system>.<name>`: derivations built by `nix flake check`.
  > v1: Output node in the schema tree with a validation badge.
  > v2: Semantic output node with output validation state and provenance.
- `formatter.<system>`: package or derivation used by `nix fmt`.
  > v1: Output node in the schema tree with a derivation preview.
  > v2: Semantic output node with optional evaluated derivation preview and state.
- `bundlers.<system>.<name>`: bundler app definitions consumed by `nix bundle`.
  > v1: Output node in the schema tree with bundler app fields.
  > v2: Semantic output node with bundler app shape hints and provenance.
- Visual: matrix or tree by system and output category; per-cell derivation or app preview.

### Non-system outputs

> v1: Schema-aware output tree container with category sections and specialized editors.

> v2: Project semantic output tree with category sections and schema hints, not a source containment tree.

- `nixosConfigurations.<name>`: instantiated NixOS configurations; `config.system.build.toplevel` must be a derivation.
  > v1: Output node in the schema tree with a configuration container preview.
  > v2: Semantic output node with configuration hints and optional evaluated preview.
- `nixosModules.<name>`: reusable NixOS modules.
  > v1: Output node in the schema tree with a module function shape hint.
  > v2: Semantic output node with module shape hints and provenance.
- `homeConfigurations.<name>`: instantiated Home Manager configurations; Home Manager convention.
  > v1: Output node in the schema tree with a configuration container preview.
  > v2: Semantic output node with configuration hints and optional evaluated preview.
- `homeManagerModules.<name>` and `homeModules.<name>`: reusable Home Manager modules; ecosystem convention.
  > v1: Output nodes in the schema tree with module function shape hints.
  > v2: Semantic output nodes with module shape hints and provenance.
- `darwinConfigurations.<name>`: instantiated nix-darwin configurations; nix-darwin convention.
  > v1: Output node in the schema tree with a configuration container preview.
  > v2: Semantic output node with configuration hints and optional evaluated preview.
- `darwinModules.<name>`: reusable nix-darwin modules; ecosystem convention.
  > v1: Output node in the schema tree with a module function shape hint.
  > v2: Semantic output node with module shape hints and provenance.
- `overlays.<name>`: Nixpkgs overlays with shape `final: prev: attributeSet`.
  > v1: Output node in the schema tree with an overlay function shape hint.
  > v2: Semantic output node with overlay fixed-point shape hints and provenance.
- `templates.<name>`: template definitions with fields `description` and `path`.
  > v1: Output node in the schema tree with template fields.
  > v2: Semantic output node with template field hints and provenance.
- `hydraJobs`: arbitrarily nested attribute set of derivations, evaluated like Hydra jobset.
  > v1: Output node in the schema tree with a nested derivation container preview.
  > v2: Semantic output node with nested derivation container hints and provenance.
- `lib`: arbitrary attribute set of library functions; common convention across flakes.
  > v1: Output node in the schema tree with a generic attribute container fallback.
  > v2: Semantic output node with generic attribute container hints and provenance.
- Visual: category sections with shape hints; module and template sections use specialized editors.

### Default names

> v1: Default marker badge on schema output nodes with a promote-to-default action.

> v2: Convention metadata on semantic output nodes, with source-anchored actions only when an editable anchor exists.

- `default` is the conventional name for default packages, apps, dev shells, templates, overlays, and modules.
- `nix build .#default` resolves `packages.<system>.default`.
- Visual: default marker badge; promote-to-default action.

## `nix flake check` expectations

### Must be derivations

> v1: Derivation shape validation badges on schema output nodes.

> v2: Semantic output validation expecting derivation values, without requiring a syntactic derivation or lambda node.

- `checks.<system>.<name>`
  > v1: Output node validation rule expecting a derivation expression node.
  > v2: Semantic output validation over computed values, not a syntactic derivation node check.
- `devShells.<system>.default` and `devShells.<system>.<name>`
  > v1: Output node validation rule expecting derivation nodes.
  > v2: Semantic output validation over dev shell values, not a syntactic derivation node check.
- `nixosConfigurations.<name>.config.system.build.toplevel`
  > v1: Nested output validation rule expecting a derivation node.
  > v2: Semantic output validation over config.system.build.toplevel values, not a syntactic node check.
- `packages.<system>.default` and `packages.<system>.<name>`
  > v1: Output node validation rule expecting derivation nodes.
  > v2: Semantic output validation over package values, not a syntactic derivation node check.

### Must be app definitions

> v1: App definition validation badge on app output nodes.

> v2: Semantic output validation for app shape, not requiring a syntactic node.

- `apps.<system>.default` and `apps.<system>.<name>` with `type = "app"` and executable `program`.
  > v1: Output node validation rule expecting type and program fields.
  > v2: Semantic output validation over app definition fields and executable program.

### Must be template definitions

> v1: Template shape validation badge on template output nodes.

> v2: Semantic output validation for template shape, not requiring a syntactic node.

- `templates.default` and `templates.<name>` with `path` and optional `description`.
  > v1: Output node validation rule expecting a path field and optional description.
  > v2: Semantic output validation over path and optional description fields.

### Must be overlays

> v1: Overlay function shape validation badge on overlay output nodes.

> v2: Semantic output validation for overlay shape, not requiring a syntactic lambda node.

- `overlays.default` and `overlays.<name>` with overlay function shape.
  > v1: Output node validation rule expecting an overlay function node.
  > v2: Semantic output validation over overlay fixed-point function shape.

### Must be NixOS modules

> v1: Module function shape validation badge on NixOS module output nodes.

> v2: Semantic output validation for NixOS module shape, not requiring a syntactic lambda node.

- `nixosModules.default` and `nixosModules.<name>`.
  > v1: Output node validation rule expecting a module function node.
  > v2: Semantic output validation over NixOS module values.

### Must be bundlers

> v1: Bundler shape validation badge on bundler output nodes.

> v2: Semantic output validation for bundler shape, not requiring a syntactic node.

- `bundlers.default` and `bundlers.<name>`.
  > v1: Output node validation rule expecting bundler app definitions.
  > v2: Semantic output validation over bundler app definition values.

### Evaluated like other tools

> v1: Semantic evaluation behavior hints on output nodes without blocking editing.

> v2: Evaluation behavior hints with provenance and state on semantic output nodes, not blocking editing.

- `hydraJobs` evaluated as nested attrset of derivations.
  > v1: Output node with a nested derivation container hint.
  > v2: Semantic output node with nested derivation evaluation hint and provenance.
- `legacyPackages.<system>` evaluated in nix-env package query style.
  > v1: Output node with a lazy package set hint.
  > v2: Semantic output node with lazy package set evaluation hint and provenance.
- Visual: validation badges mirroring these rules; do not mark non-standard outputs as errors.

## Legacy aliases

These old names still work but emit warnings:

- `defaultPackage.<system>` maps to `packages.<system>.default`.
  > v1: Migration warning badge and rename action on the packages output node.
  > v2: Migration metadata with a source-anchored rename action only when an editable anchor exists.
- `defaultApps.<system>` maps to `apps.<system>.default`.
  > v1: Migration warning badge and rename action on the apps output node.
  > v2: Migration metadata with a source-anchored rename action only when an editable anchor exists.
- `defaultTemplate` maps to `templates.default`.
  > v1: Migration warning badge and rename action on the templates output node.
  > v2: Migration metadata with a source-anchored rename action only when an editable anchor exists.
- `defaultBundler.<system>` maps to `bundlers.<system>.default`.
  > v1: Migration warning badge and rename action on the bundlers output node.
  > v2: Migration metadata with a source-anchored rename action only when an editable anchor exists.
- `overlay` maps to `overlays.default`.
  > v1: Migration warning badge and rename action on the overlays output node.
  > v2: Migration metadata with a source-anchored rename action only when an editable anchor exists.
- `devShell.<system>` maps to `devShells.<system>.default`.
  > v1: Migration warning badge and rename action on the devShells output node.
  > v2: Migration metadata with a source-anchored rename action only when an editable anchor exists.
- `nixosModule` maps to `nixosModules.default`.
  > v1: Migration warning badge and rename action on the nixosModules output node.
  > v2: Migration metadata with a source-anchored rename action only when an editable anchor exists.
- Visual: migration warning with rename action.

## `nix flake show`

> v1: Output tree preview view matching the nix flake show structure with a JSON fallback action.

> v2: Project semantic flake output view, not a static source tree, with the show command in the action layer.

- Displays top-level output attributes and standard subattributes as a tree.
- Flags: `--all-systems`, `--json`, `--legacy`, `--pretty`, `--no-pretty`.
- Visual: output tree preview matching `nix flake show` structure; JSON export action.

## Editor representation notes
- Present outputs as a typed schema tree with category-specific widgets.
- Show system matrix for per-system outputs and keep `default` markers visible.
- Validate against Nix check rules without blocking arbitrary custom outputs.
- Link each output to the producing expression in `outputs`.
