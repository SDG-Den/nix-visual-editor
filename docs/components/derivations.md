# Derivations

Scope: `derivation` input attributes, outputs, advanced attributes, and derivation kinds. Source: Nix 2.36 Reference Manual, "Derivations", "Advanced Attributes".

## Core call

### `derivation` / `builtins.derivation`

> v1: Expression graph call node linked to a containment container whose fields render as leaf field panels.

> v2: Call node separate from its literal attrset argument container, which is a leaf only when no nested literal attrset is present.

- Takes one attribute set.
- Returns an attribute set with output attributes, `outPath`, and `drvPath`.
- Produces a store derivation as a side effect of evaluation.
- Side effects of evaluation happen when the derivation is forced.
- Visual: derivation node with required-field validation; output and `drvPath` preview; builder details.

## Required input attributes

### `name`

> v1: Leaf field panel with a string input and store-path preview.

> v2: Leaf field row in the literal attrset container; the store path preview is an optional evaluated derived value.

- Type: string.
- Meaning: symbolic name used in derivation and output store paths.
- Store path shape: `/<store>-<hash>-<name>.drv`; outputs add `-<output>` except `out`.
- Visual: name field with store path preview; invalid character validation.

### `system`

> v1: Leaf field panel with a search field for known systems and a pure-evaluation warning.

> v2: Leaf field row whose system suggestions and purity warning come from workspace evaluation context.

- Type: string, for example `"x86_64-linux"`.
- Meaning: build platform.
- Note: `builtins.currentSystem` is unavailable in pure evaluation; flakes typically pass system from the system list.
- Visual: system picker; pure-evaluation warning for `currentSystem`.

### `builder`

> v1: Leaf field panel with a path or executable search field and string interpolation preview.

> v2: Leaf field row with path or executable suggestions, raw fallback, and optional interpolation preview.

- Type: path or string.
- Meaning: executable that performs the build.
- Path values are copied into the store.
- Visual: builder field with path or executable picker; string interpolation preview.

## Optional input attributes

### `args`

> v1: Leaf field panel with an ordered list field.

> v2: Ordered list field row in the leaf panel, since list order is semantic.

- Type: list of strings.
- Default: `[]`.
- Meaning: arguments passed to builder.
- Visual: ordered argument list editor.

### `outputs`

> v1: Leaf field panel with an ordered list and per-output path preview.

> v2: Ordered list field row with optional evaluated derived previews for each output path.

- Type: list of strings.
- Default: `[ "out" ]`.
- Meaning: symbolic outputs; each name receives an environment variable with its output path.
- Default output: first item in the list; selecting an output returns that output's derivation view.
- Naming: `out` output uses the derivation name directly; others append `-<output>`.
- Visual: outputs list with drag reorder; default-output marker on first item; output path preview per name.

### Environment attributes

> v1: Generic attribute rows in the containment container with value coercion previews and dependency edges.

> v2: Generic binding rows in the same literal attrset container with optional coercion previews.

- Every other attribute becomes an environment variable for the builder.
- Coercions: strings unchanged; integers decimal; floats decimal or scientific; paths copied to store; derivations become default output path; lists joined with spaces; `true` becomes `1`; `false` and `null` become empty string.
- Visual: key/value table with coercion preview; dependency badges for paths and derivations.

## Advanced attributes

### Input control

> v1: Grouped leaf field panel for advanced derivation input controls.

> v2: Grouped field rows in the literal attrset container for advanced input controls.

- `exportReferencesGraph`: list of alternating name and path pairs for closure graph export.
  > v1: Leaf field panel for an alternating name and path list.
  > v2: List field row in the leaf panel for alternating name and path pairs.
- `passAsFile`: list of attribute names passed as files; adds `<name>Path` environment variables.
  > v1: Leaf field panel for a list of attribute names with derived environment variable hints.
  > v2: List field row for attribute names with derived environment variable hints.
- `__structuredAttrs`: serialize derivation attributes to a JSON file instead of environment variables.
  > v1: Search field toggle that changes the derivation field panel mode.
  > v2: Boolean field row that switches the leaf panel to structured mode.
- `__impure`: mark an impure derivation; gated by `impure-derivations`.
  > v1: Search field toggle with semantic feature gating and warning badge.
  > v2: Boolean field row with feature gating from workspace evaluation context, not semantic enrichment.
- `impureEnvVars`: list of environment variables passed through from calling environment.
  > v1: Leaf field panel for a list of environment variable names.
  > v2: List field row for environment variable names in the leaf panel.
- Visual: advanced section with grouped controls; structured-attrs mode changes environment editor behavior; impure badge.

### Output checks

> v1: Grouped leaf field panels for output reference and output-check validation.

> v2: Grouped field rows in the literal attrset container for output references and checks.

- `allowedReferences`, `allowedRequisites`, `disallowedReferences`, `disallowedRequisites`: lists of allowed or forbidden store paths or output names.
  > v1: Leaf field panels for lists of store paths or output names.
  > v2: List field rows for allowed or forbidden store paths and output names.
- `outputChecks`: per-output checks when using structured attributes; keys include `maxSize`, `maxClosureSize`, `ignoreSelfRefs`, allowed and disallowed reference lists.
  > v1: Nested leaf field panel per output for structured attribute checks.
  > v2: Nested literal attrset container per output, making the parent container non-leaf.
- `unsafeDiscardReferences`: per-output boolean map under structured attributes.
  > v1: Nested search field map per output for boolean flags.
  > v2: Nested literal attrset container of boolean rows per output, making the parent container non-leaf.
- Visual: output-check builder per output; conflicting-option warning between top-level and structured forms; size inputs with unit formatting.

### Build scheduling

> v1: Grouped leaf field panels for derivation build scheduling.

> v2: Grouped field rows in the literal attrset container for build scheduling.

- `preferLocalBuild`: prefer building locally.
  > v1: Search field toggle with local build hint.
  > v2: Boolean field row in the leaf panel with local build hints.
- `allowSubstitutes`: disable substitution when false.
  > v1: Search field toggle with substitution hint.
  > v2: Boolean field row in the leaf panel with substitution hints.
- `requiredSystemFeatures`: list of required system features.
  > v1: Leaf field panel for a list of system feature names.
  > v2: List field row for system feature names in the leaf panel.
- Visual: scheduling toggles; local and remote build hints.

### Derivation kinds

> v1: Search field selector for derivation kind with semantic validation of required attributes.

> v2: Editor action group over derivation attributes; kinds are not literal source fields.

- Input-addressed: default.
  > v1: Search field choice in the derivation kind selector.
  > v2: Editor action selecting the default input-addressed attribute set.
- Fixed-output: requires `outputHash`, `outputHashAlgo`, `outputHashMode`.
  > v1: Search field choice requiring hash attribute fields.
  > v2: Editor action that sets required hash attributes for fixed-output validation.
- Content-addressed floating: requires `__contentAddressed = true` (gated by `ca-derivations`), `outputHashAlgo`, `outputHashMode`, and no `outputHash`.
  > v1: Search field choice with semantic feature gating and required hash fields.
  > v2: Editor action that sets content-addressed attributes and flags workspace feature gating.
- Invalid combinations are errors.
  > v1: Semantic validation error badge on conflicting derivation kind fields.
  > v2: Editor action validation error over conflicting derivation attributes.
- Visual: kind selector showing required and forbidden attributes for each kind; experimental feature badge for content-addressed and impure modes.

### Hash attributes

> v1: Grouped leaf field panels for derivation output hash attributes.

> v2: Grouped field rows in the literal attrset container for output hash attributes.

- `outputHash`: hex, nix32, or SRI string.
  > v1: Leaf field panel with raw text input and format detection.
  > v2: Leaf field row with typed scalar validation and raw text fallback.
- `outputHashAlgo`: `md5`, `sha1`, `sha256`, `sha512`, `blake3` (gated by `blake3-hashes`), or `null` with SRI.
  > v1: Search field for supported algorithms with availability gating.
  > v2: Search field row over supported algorithms with availability gating.
- `outputHashMode`: `flat`, `recursive`, `nar`, `text` (gated by `dynamic-derivations`), `git` (gated by `git-hashing`).
  > v1: Search field for hash modes with availability gating.
  > v2: Search field row over hash modes with availability gating.
- Visual: hash input with format detection; algorithm selector; mode selector with availability gating.

## Output references and helpers

- `placeholder output`: placeholder string inside build scripts for an output path.
  > v1: Search field chip bound to the containing derivation output list.
  > v2: Reference search chip bound to the containing derivation output list.
- `outputOf derivation-reference output-name`: reference a derivation output, gated by `dynamic-derivations` where applicable.
  > v1: Expression graph reference node linked to the selected derivation output.
  > v2: Expression graph call node referencing the selected derivation output, gated by workspace feature context.
- `addDrvOutputDependencies`: convert constant derivation context to derivation-deep.
  > v1: Expression graph call node with dependency context badge.
  > v2: Expression graph call node converting constant derivation context to derivation-deep, distinct from discard.
- `unsafeDiscardOutputDependency`: remove output dependency context.
  > v1: Expression graph call node with dependency context badge.
  > v2: Expression graph call node removing output dependency context, distinct from addDrvOutputDependencies.
- Visual: placeholder chips bound to output list; output reference picker; context badges.

## Stdenv layer

> v1: Distinct package container node separate from the raw derivation container, with package-layer field panels and semantic hints.

> v2: stdenv.mkDerivation is a call node linked to the same literal attrset container, not a duplicate package container.

- `stdenv.mkDerivation` is a Nixpkgs layer over `derivation`.
- Builder attributes, phases, and meta fields belong to the package layer; see `packages-and-overlays.md`.
- Visual: distinct package node versus raw derivation node; do not confuse `mkDerivation` attributes with raw `derivation` attributes.

## Editor representation notes
- Show required-field errors before evaluation.
- Derive output path previews from name and outputs.
- Group advanced attributes and hide them behind disclosure controls.
- Mark experimental or impure features inline and link to `experimental-features.md`.
