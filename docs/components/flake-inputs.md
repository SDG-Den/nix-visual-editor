# Flake Inputs

Scope: input declarations, reference forms, follows, transitive overrides, non-flake inputs, and lock mapping. Source: Nix 2.36 Reference Manual, "Flake inputs", "Flake references", "Lock files".

## Input declaration forms

### URL shorthand

> v1: Leaf field panel with a search field for flake references and an expand-to-fields action.

> v2: Source input declaration row with a reference field using parsed input plus suggestions and raw fallback.

- Form: `inputs.<name>.url = "github:NixOS/nixpkgs/nixos-unstable";`.
- Equivalent to an attribute set with `type` and fields parsed from the URL.
- Visual: single-line reference input with parsed type badge and expand-to-attributes action.

### Attribute set form

> v1: Structured leaf field panel with type-specific fields and a required type search field.

> v2: Literal attrset input declaration container with type-specific field rows.

- Form: `inputs.<name> = { type = "github"; owner = "NixOS"; repo = "nixpkgs"; ref = "nixos-unstable"; };`.
- Required field: `type`.
- Visual: structured input editor with fields for the selected type.

### Path input shorthand

> v1: Path search field constrained to the current flake tree with an out-of-tree error state.

> v2: Source path reference field with a local path picker, raw fallback, and out-of-tree validation.

- Form: `inputs.local = ./path/to/flake;` or `path:./sub/dir`.
- Relative path in `flake.nix` resolves relative to that `flake.nix` and must remain in the same tree; `../` that escapes the tree is invalid.
- Visual: path picker constrained to current flake tree; out-of-tree error marker.

## Input attributes

### Reference identity

> v1: Grouped leaf fields in the input declaration form with type-dependent visibility.

> v2: Type-dependent fields in the source input declaration with known search catalogs and raw fallback.

- `type`: one of `indirect`, `path`, `git`, `mercurial`, `tarball`, `file`, `github`, `gitlab`, `sourcehut`.
- `id`: registry id for `indirect`.
- `url`: repository or archive URL for `git`, `mercurial`, `tarball`, `file`.
- `path`: local path for `path`.
- `owner`, `repo`: repository identifiers for `github`, `gitlab`, `sourcehut`.
- `host`: alternate self-hosted host for forge reference types.
- Visual: type-dependent attribute form.

### Revision and subtree selection

> v1: Grouped leaf fields for revision, directory, and hash inputs with a pin indicator.

> v2: Source input attribute rows for ref, rev, dir, and narHash with parsed suggestions and validation.

- `ref`: branch or tag name.
- `rev`: commit hash.
- `dir`: subdirectory containing `flake.nix`.
- `narHash`: expected NAR hash in SRI format.
- Visual: ref and rev fields with pin indicator; `dir` breadcrumb; narHash field with SRI validation.

### Locked metadata

> v1: Read-only semantic enrichment chips on the input node.

> v2: Read-only resolved metadata from lock parsing, separate from editable source input attributes.

- `revCount`: number of ancestors of `rev` where available.
- `lastModified`: timestamp in seconds since Unix epoch.
- In lock files, `lastModified` and `lastModifiedDate` may be exposed to outputs.
- Visual: read-only metadata chips, never user-editable input fields.

### Flake toggle

> v1: Search field toggle with a non-flake input badge and source tree view.

> v2: Boolean source field row with non-flake source tree behavior shown semantically.

- `flake = false`: input is fetched as a source tree and not evaluated as a flake.
- Result: passed to `outputs` as a source tree with `outPath`, not its flake outputs.
- Visual: non-flake input badge; outputs browser treats the input as source tree only.

### Implicit inputs

> v1: Implicit input indicator in the input graph with a materialize action.

> v2: Implicit input indicator derived from usage with an explicit edit action to add a source declaration.

- An input expected in the outputs function but absent from `inputs` defaults to `{ type = "indirect"; id = "<name>"; }`.
- Visual: implicit input indicator; action to materialize declaration in `inputs`.

## Follows and overrides

### Follows

> v1: File overview input graph edge to the follows target plus a follows picker search field.

> v2: Source input follows attribute with a file overview follows edge and parsed input suggestions.

- Form: `inputs.<name>.follows = "other-input/sub-input";`.
- Value: `/`-separated path of input names from the root flake.
- `follows = ""` points at the root flake.
- Visual: follows picker showing the input graph; edge drawn from this input to target node.

### Transitive input override

> v1: File overview input graph edge with an override badge on nested input nodes.

> v2: Source nested input declaration with a follows or override link in the input graph.

- Form: `inputs.<a>.inputs.<b> = ...;` or `inputs.<a>.inputs.<b>.follows = "...";`.
- Semantics: overrides a dependency declared by input `a`.
- Visual: nested input tree; override badge on the overridden edge; override and follows can combine.

### Input graph

> v1: File overview input nodes and edges with cycle highlighting and lock state labels.

> v2: File overview input graph nodes and follows edges whose cycles are neutral fixed points unless evaluation reports an error.

- Inputs form a directed graph; cycles are possible.
- Visual: graph view with nodes labeled by input path, lock state, and source; cycle edges highlighted.

## Self-attributes

- `inputs.self.submodules = true`: fetch Git submodules when this flake is used as an input.
  > v1: Self node boolean field panel in the input graph.
  > v2: Editable source attribute with its own anchor and separate resolved metadata.
- `inputs.self.lfs = true`: fetch Git LFS files when this flake is used as an input.
  > v1: Self node boolean field panel in the input graph.
  > v2: Editable source attribute with its own anchor and separate resolved metadata.
- Visual: self node properties in input graph.

## Lock correspondence

- Each input declaration maps to `original` in the lock node.
  > v1: File overview input node fields split between original and locked panels.
  > v2: Source input declaration links to a lock node whose original field comes from flake.lock parsing.
- Resolved revision or content maps to `locked`.
  > v1: Locked metadata chips on the file overview input node.
  > v2: Lock node locked field comes from flake.lock parsing with provenance and state.
- Locked fields are authoritative for what `outputs` receives.
  > v1: Read-only locked fields in the input node semantic enrichment panel.
  > v2: Locked fields from flake.lock parsing are authoritative for outputs while source declarations remain editable.
- Visual: side-by-side original and locked view per input; update diff preview.
