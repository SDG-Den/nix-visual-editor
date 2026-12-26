# flake-utils

Scope: pure Nix flake utility functions from `numtide/flake-utils`. Source: flake-utils README.

## Exposed library

- Accessed as `inputs.flake-utils.lib`.
  > v1: scope link from the pinned `flake-utils` input to the library namespace, with semantic enrichment for available entries.
  > v2: read-only library namespace view linked from the pinned flake input, not a source container or leaf panel, with catalog provenance and state.
- Pure Nix functions, no Nixpkgs dependency.
  > v1: expression graph library nodes with no Nixpkgs scope requirement and raw text fallback.
  > v2: library entries live in the read-only catalog view with provenance and state from the pinned input, not as source containers.
- Visual: library completion group for `flake-utils.lib` functions and constants.

## System constants

### `system`

> v1: schema-backed leaf panel mapping known system names to search choices in system fields.

> v2: read-only library value and suggestion source for system fields, not a search field or editable leaf panel.

- Attribute set mapping system names to themselves, for example `system.x86_64-linux == "x86_64-linux"`.
- Purpose: typo safety and completion for system strings.
- Visual: system selector using known system names; unknown system warning.

### `allSystems`

> v1: read-only leaf list panel expanded from semantic enrichment with system value search.

> v2: read-only library list value and suggestion source for systems, with catalog provenance and state.

- List of all systems known to Nixpkgs.
- Visual: read-only list chip; expansion preview.

### `defaultSystems`

> v1: leaf list panel showing the effective default system values from pinned flake input configuration.

> v2: read-only library value and suggestion source whose effective list depends on the resolved systems input, with raw fallback always available.

- Default list: `x86_64-linux`, `aarch64-linux`, `x86_64-darwin`, `aarch64-darwin`.
- Overridable by changing the `systems` input of the flake-utils flake.
- Visual: default list display with override status badge.

### Systems input override

> v1: file overview flake input edge with a `follows` link and effective default systems preview.

> v2: flake input follow edge in the file overview plus an effective defaultSystems preview as a derived value with provenance and state.

- Pattern: `inputs.systems.url = "github:nix-systems/x86_64-linux";` and `inputs.flake-utils.inputs.systems.follows = "systems";`.
- Visual: input override graph edge; effective defaultSystems preview.

## System iteration

### `eachSystem`

> v1: expression graph iteration wrapper node showing the generated system matrix from its function pin.

> v2: expression graph call node whose generated system matrix and outputs are symbolic or evaluation-derived values with provenance and state.

- Form: `eachSystem systems (system: attributes)`.
- Semantics: builds an attribute set whose per-system attributes are injected under `<name>.<system>`, for example `{ hello = { x86_64-linux = 42; }; }`.
- Visual: iteration wrapper node showing generated system matrix; collapsible result preview.

### `eachSystemPassThrough`

> v1: expression graph pass-through wrapper node with attributes remaining at the top level.

> v2: expression graph call node whose pass-through outputs are symbolic or evaluation-derived values with provenance and state.

- Form: `eachSystemPassThrough systems (system: attributes)`.
- Semantics: calls function per system but does not inject the `<system>` attribute layer; useful for system-independent outputs.
- Visual: pass-through wrapper showing attributes remain at top level.

### `eachDefaultSystem`

> v1: expression graph wrapper node pre-populated with `defaultSystems` search choices.

> v2: expression graph call node pre-populated with defaultSystems library suggestions, with generated outputs as symbolic or evaluation-derived values with state.

- `eachSystem` pre-populated with `defaultSystems`.
- Visual: default system list chips; generated outputs preview.

### `eachDefaultSystemPassThrough`

> v1: expression graph pass-through wrapper node pre-populated with `defaultSystems` search choices.

> v2: expression graph call node pre-populated with defaultSystems library suggestions, with pass-through outputs as symbolic or evaluation-derived values with state.

- `eachSystemPassThrough` pre-populated with `defaultSystems`.
- Visual: pass-through wrapper with default system list.

## Flake composition helpers

### `mkApp`

> v1: expression graph call node with schema-backed argument fields for `drv`, `name`, and `exePath`.

> v2: expression graph call node with source argument rows, schema field hints only when a pinned catalog version is known, and optional derived result preview with state.

- Form: `mkApp { drv; name ? drv.pname or drv.name; exePath ? drv.passthru.exePath or "/bin/${name}"; }`.
- Purpose: build the standard `apps` output structure.
- Visual: form fields for `drv`, optional `name`, optional `exePath`; result preview.

### `meld`

> v1: expression graph call node with a subflake search list and merged output container preview.

> v2: expression graph call node with subflake references resolved as known references or raw fallback, and a merged output preview as an optional derived value with state.

- Form: `meld attrs pathList`.
- Purpose: merge subflakes using common inputs.
- Visual: subflake list and merged output tree.

### `flattenTree`

> v1: expression graph call node with a tree-to-flat table preview and key rename fields.

> v2: expression graph call node whose flattened key/value table is a derived preview using slash-joined keys, with no rename fields.

- Form: `flattenTree attrs`.
- Purpose: flatten nested package sets respecting `recurseIntoAttrs`; keys use `/` separators.
- Visual: tree-to-flat table preview; renamed key preview.

### `simpleFlake`

> v1: expression graph call node with schema-backed configuration fields and generated outputs preview.

> v2: expression graph call node with source configuration rows, schema hints only when a pinned catalog version is known, and generated outputs as optional derived values with state.

- Inputs: `self`, `nixpkgs`, `name`, optional `config`, `overlay`, `preOverlays`, `shell`, `systems`.
- Purpose: produce a standard package flake output from a simple overlay and shell project.
- Visual: configuration form; generated outputs preview; file pickers for overlay and shell.

## Editor representation notes
- Recognize `eachSystem` and `eachDefaultSystem` as system-matrix generators and show their output shape.
- Prefer `system.<name>` completion over raw string system literals.
- Show the effective default system list after input overrides.
