# Flakes

Scope: flake structure, `flake.nix` schema, `flake.lock`, flake references, and flake commands. Source: Nix 2.36 Reference Manual, "nix flake", "Flake format", "Lock files", "Flake references".

## Flake definition

### Flake root

> v1: File overview node paired with `flake.nix` and `flake.lock` in the file tree.

> v2: File overview root or nested flake node paired with `flake.nix` and `flake.lock` and having no editable source anchor.

- A filesystem tree containing `flake.nix` at its root, typically a Git repository or tarball.
- Flake inputs may point to subdirectories with `dir`.
- Visual: flake root indicator; `flake.nix` and `flake.lock` paired in file tree.

### `flake.nix` top-level attributes

> v1: Schema-aware top-level container with fields for known flake attributes.

> v2: Literal top-level attrset container when written literally; computed flake expressions remain expression nodes with optional schema hints.

- `description`: short one-line description string.
- `inputs`: attribute set of dependencies; see `flake-inputs.md`.
- `outputs`: function from input set to flake output attribute set; see `flake-outputs.md`.
- `nixConfig`: attribute set of Nix configuration options applied when evaluating the flake.
- Visual: schema-aware top-level editor with these four sections; unknown top-level key warning.

### `outputs` function

> v1: Expression graph function node whose input pins connect to the inputs table.

> v2: Expression node whose per-input pins appear only when parameter shape is known, with `self` as a fixed-point reference.

- Receives an attribute set of input flake outputs keyed by input name, plus `self`.
- Each input value also contains metadata: `outPath`, and where applicable `rev`, `revCount`, `lastModified`, `lastModifiedDate`, `narHash`.
- Returns an attribute set.
- Visual: arguments shown as input chips connected to the inputs table; `self` marked automatic; return schema hints per output.

### `nixConfig`

> v1: Leaf field panel with `nix.conf` option search fields and security warning badges.

> v2: Leaf field container with catalog-backed setting suggestions, typed or raw values, and separate security confirmation state.

- Sets `nix.conf` options during evaluation.
- Without `accept-flake-config`, only an allowlist applies without confirmation: `bash-prompt`, `bash-prompt-prefix`, `bash-prompt-suffix`, `flake-registry`, `commit-lock-file-summary`.
- Visual: nixConfig table with allowed and requires-confirmation badges; security notice for disallowed keys.

## Inputs and self

### Inputs

> v1: Input declaration rows in the schema container with reference fields and lock status.

> v2: Source input declaration rows linked to lock nodes parsed from `flake.lock`, with lock state kept separate.

- Declared as `inputs.<name>.url = "...";` or `inputs.<name> = { ... };`.
- Attribute set form mirrors flake reference attributes.
- Inputs expected by the `outputs` function but not declared become implicit `indirect` inputs.
- Visual: input table with reference type, revision, lock status, and follows edges.
- Detailed components: `flake-inputs.md`.

### `self` input

> v1: File overview self node with read-only property fields and source toggles.

> v2: Editable source declaration for `self` whose `submodules` and `lfs` attributes have separate resolved metadata.

- Refers to this flake's outputs and source tree.
- Special self-attributes:
  - `inputs.self.submodules = true`: fetch Git submodules when used as input.
  - `inputs.self.lfs = true`: fetch Git LFS files when used as input.
- Visual: self node in input graph; submodules and LFS toggles.

## Lock file

### `flake.lock` structure

> v1: File overview lock graph nodes and edges with original versus locked diff panels.

> v2: Lock graph nodes parsed from `flake.lock`, with `original` and `locked` fields owned by lock nodes and separate from source input declarations.

- UTF-8 JSON file.
- Fields: `version`, `root`, `nodes`.
- Node fields: `inputs` (name to node label), `original` (input spec from `flake.nix` as fetchTree arguments), `locked` (resolved fetchTree arguments), `flake` (boolean, false for non-flake input).
- Root node omits `original` and `locked`.
- Locked attributes are final and are what inputs expose to `outputs`.
- Lock graph can contain cycles, including mutual flake dependencies.
- `follows = ""` in the input graph points at the root flake.
- Visual: lock graph viewer with node labels, original versus locked diff, rev and narHash display, cycle indicator.

### Lock behavior

> v1: Semantic lock freshness status with update diff previews.

> v2: Lock freshness and update diffs are optional external actions with network and evaluation states.

- Nix automatically generates and uses `flake.lock`.
- Lock files lock direct and transitive dependencies.
- With a valid lock file, Nix does not read dependency lock files.
- Lock file generation does consult dependency lock files by default.
- Visual: lock freshness badge; update action preview showing changed nodes.

## Flake references

### Attribute set representation

> v1: Structured input expression node with per-reference-type leaf fields.

> v2: Source input reference expression with type-specific fields and parsed input metadata.

- Attribute set form with required `type` and type-specific fields.
- Visual: structured input builder per reference type.

### URL-like representation

> v1: Search field for flake references with parsed type badge and attribute expansion.

> v2: Reference field with parsed input plus suggestions and raw syntax fallback.

- Syntax examples: `github:NixOS/nixpkgs`, `github:NixOS/nixpkgs/nixos-20.09`, `git+https://...`, `path:/abs/path`, `./relative/path`, `nixpkgs`.
- Visual: reference text input with parsed type and attribute breakdown.

### Path-like representation

> v1: Search field for path references with detected git or path type and upward search hint.

> v2: Path reference field with local path selection and parsed git or path type, keeping raw fallback.

- Absolute or `./` relative path; if inside a Git repository treated as `git+file:`, otherwise `path:`.
- If directory lacks `flake.nix`, Nix searches upward to repository root, filesystem root, or mount boundary.
- Visual: path reference with detected Git or path type and upward search indicator.

### Reference attributes

> v1: Type-dependent leaf field panels in the input reference form.

> v2: Type-dependent field rows in the source reference expression, with parsed attributes and optional metadata.

- Generic: `type`, `dir`, `narHash`.
- Git and Mercurial: `url`, `ref`, `rev`; locked metadata may add `revCount`, `lastModified`.
- Path: `path`.
- Indirect: `id` looked up in flake registry.
- GitHub, GitLab, SourceHut: `owner`, `repo`, optional `ref` or `rev`, optional `host`.
- Tarball and file: `url`.
- Visual: attribute form adapts to type; `dir`, `rev`, `ref`, `narHash` fields highlighted.

### Reference types

> v1: Search field choices for reference types with per-type fields and URL preview.

> v2: Reference type choices backed by parsed input metadata with suggestions and raw fallback.

- `indirect`: registry lookup, form `[flake:]<id>(/<rev-or-ref>)?`.
  > v1: Search field choice with registry id lookup and revision fields.
  > v2: Reference type choice with registry lookup suggestions and raw input fallback.
- `path`: local directory tree.
  > v1: Search field choice with a local directory path field.
  > v2: Reference type choice with a local path picker and raw path fallback.
- `git`: Git repository over http, https, ssh, git, or file; `shallow` option available.
  > v1: Search field choice with repository URL, ref, rev, and shallow fields.
  > v2: Reference type choice with parsed repository fields, ref or rev suggestions, and raw fallback.
- `mercurial`: Mercurial repository.
  > v1: Search field choice with repository URL, ref, and rev fields.
  > v2: Reference type choice with parsed repository fields and raw fallback.
- `tarball`: tarball archive; archive extensions may omit the `tarball+` prefix.
  > v1: Search field choice with an archive URL field.
  > v2: Reference type choice with parsed archive URL fields and raw fallback.
- `file`: plain file or directory archive.
  > v1: Search field choice with an archive URL field.
  > v2: Reference type choice with parsed archive URL fields and raw fallback.
- `github`: GitHub repository via tarball fetch; optional `host`.
  > v1: Search field choice with owner, repo, ref, rev, and host fields.
  > v2: Reference type choice with parsed owner, repo, ref, rev, and host fields.
- `gitlab`: GitLab repository via tarball fetch; optional `host`; subgroups percent-encoded.
  > v1: Search field choice with host, owner, repo, ref, rev, and subgroup encoding hint.
  > v2: Reference type choice with parsed host, owner, repo, ref, rev, and subgroup fields.
- `sourcehut`: SourceHut repository via tarball fetch; optional `host`.
  > v1: Search field choice with owner, repo, ref, rev, and host fields.
  > v2: Reference type choice with parsed owner, repo, ref, rev, and host fields.
- Visual: type picker with per-type fields and URL preview.

## Flake commands

- `nix flake init`: create a flake from a template in current directory.
  > v1: Command palette entry with safe preview text and no automatic execution.
  > v2: Action layer mutating operation with read-only preview and explicit confirmation, not an expression or file overview node.
- `nix flake new`: create a flake from a template in a specified directory.
  > v1: Command palette entry with editable target directory preview.
  > v2: Action layer mutating operation with target directory preview and explicit confirmation.
- `nix flake clone`: clone flake repository.
  > v1: Command palette entry with source and destination reference preview.
  > v2: Action layer mutating operation with source and destination preview and explicit confirmation.
- `nix flake archive`: copy flake and inputs to store.
  > v1: Command palette entry with copyable command text and no automatic execution.
  > v2: Action layer mutating operation copying flake and inputs to the store with explicit confirmation.
- `nix flake check`: evaluate flake and run checks; see `flake-outputs.md`.
  > v1: Command palette entry linked to flake output validation.
  > v2: Action layer operation linked to semantic flake output validation, not a source node.
- `nix flake show`: show outputs with tree rendering.
  > v1: Command palette entry linked to the output tree preview.
  > v2: Action layer read-only preview linked to the project semantic flake output view.
- `nix flake metadata` (and older `info`): show metadata.
  > v1: Command palette entry linked to read-only metadata previews.
  > v2: Action layer read-only preview showing external flake metadata with provenance and state.
- `nix flake lock`: create missing lock file entries.
  > v1: Command palette entry with lock file diff preview.
  > v2: Action layer mutating operation with lock diff preview, network state, and explicit confirmation.
- `nix flake update`: update lock file.
  > v1: Command palette entry with lock file diff preview before action.
  > v2: Action layer mutating operation with optional lock update diff and network and evaluation states.
- `nix flake prefetch`, `nix flake prefetch-inputs`: fetch inputs to store.
  > v1: Command palette entry with input fetch preview.
  > v2: Action layer operation fetching inputs to the store with network state and explicit execution.
- Visual: command palette entries with safe preview and copyable command text; never execute mutating commands without explicit user action.

## Editor representation notes
- Treat `flake.nix` as a schema language: inputs, outputs, nixConfig, and standard outputs get dedicated widgets.
- Link input declarations to lock entries and to usages in `outputs`.
- Show lock diff before any update action.
- Separate flake metadata such as `rev`, `revCount`, `lastModified`, `narHash` into read-only chips.
