# Paths and Lookup Paths

Scope: path literals, path interpolation, lookup paths, and path-related builtins. Source: Nix 2.36 Reference Manual, "Path" type, "Path literal", "Lookup path", "Import from derivation".

## Path literal forms

### Relative path

> v1: Path chip in the expression graph or leaf field resolving relative to the source file directory, with file drop target.

> v2: Relative path is an expression graph literal node in expression positions and a path field widget in leaf panels, with static base resolution and a file drop target.

- Forms: `./foo`, `../bar`, `./.`.
- Resolution: relative to the base directory of the file containing the expression.
- Requirement: at least one slash must be present for the token to be a path; `builder.sh` is parsed as attribute selection.
- Visual: path chip with resolved absolute target preview, base directory label, open-file action.

### Absolute path

> v1: Path chip expression node with resolved target preview and portability warning from semantic enrichment.

> v2: Absolute path is an expression graph literal node or leaf panel path widget, with static normalization and derived portability indicators carrying provenance and state.

- Form: starts with `/`, for example `/etc`.
- Semantics: canonical POSIX path; no trailing or duplicate slashes, no `.` or `..` components.
- Visual: path chip marked absolute; portability warning on hardcoded absolute paths.

### Home-relative path

> v1: Path chip expression node resolving from the home directory with a purity warning state.

> v2: Home-relative path is an expression graph literal node or leaf panel path widget, with a purity warning as optional derived data with explicit state.

- Form: starts with `~/`, for example `~/.config`.
- Resolution: expands relative to the user's home directory.
- Restriction: disallowed in pure evaluation mode.
- Visual: path chip marked home-relative; purity warning when pure evaluation is active.

### Path interpolation

> v1: Path chip in the expression graph or leaf field with interpolation slots and slash-prefix validation.

> v2: Path literal with interpolation slots is an expression graph node or leaf field widget whose slots can hold expression nodes or container references, with static slash-prefix validation.

- Form: `./a/${foo}/b.${bar}.nix`.
- Rule: at least one slash must appear before any interpolated expression.
- Visual: path node with interpolation slots; ambiguity hint where `a.${foo}/b` would parse as division.

### Path normalization

> v1: Normalized target preview shown on the path chip while canonical source text stays unchanged.

> v2: Path normalization is static analysis shown as a target preview on the path chip while canonical source text remains unchanged.

- Path values drop trailing and duplicate slashes and simplify `.` and `..`; symlinks are not resolved.
- Visual: normalized target displayed next to the literal.

## Lookup paths

### Lookup path literal

> v1: Lookup-path chip in the expression graph or leaf field resolved through search path enrichment, with an unresolved state.

> v2: Lookup path literal is an expression graph node or leaf panel path widget resolved against runtime search path configuration with a visible unavailable or unresolved state.

- Form: `<identifier>` or `<identifier/suffix/>`, for example `<nixpkgs>` or `<nixpkgs/nixos>`.
- Resolution: matches entries in `builtins.nixPath`, which comes from `$NIX_PATH` and configuration.
- Desugaring: equivalent to `builtins.findFile builtins.nixPath "nixpkgs"`.
- Visual: lookup-path chip showing resolved source; registry and channel badge; unresolved warning.

### Search path entry

> v1: Search path entry rows in a leaf field panel or file overview, showing resolution order.

> v2: Search path entries are runtime or external rows shown in the inspector or file overview with resolution order and explicit provenance.

- Shape: attribute set with `prefix` and `path`.
- Path forms: filesystem path, HTTP(S) tarball URL, `channel:<name>`, `flake:<flake-ref>`.
- Visual: search path table viewer per file; resolution order shown.

## Path semantics

### Store copy on string coercion

> v1: Store-copy warning and context state attached to the coercion or interpolation node, with raw text fallback.

> v2: Store copy on coercion is optional derived information with loading, ready, partial, stale, unavailable, and error states attached to the coercion or interpolation node.

- Interpolating a path into a string copies the file or directory into the Nix store and yields the store path string.
- `string + path` also copies the path and produces a string.
- `path + string` produces a path and the string must not carry store path context.
- `path + path` produces a path.
- Visual: store-copy warning on coercion; store path preview; context inspector linking to `coercion-and-context.md`.

### Path existence

> v1: Existence and readability indicators from optional enrichment on the path chip, marked unknown when unavailable.

> v2: Path existence indicators are optional derived data with visible loading, ready, partial, stale, unavailable, or error states.

- A path value may refer to a non-existent file; coercion to store or import requires readability.
- Visual: existence indicator (exists, missing, unknown), read permission indicator.

## Path-related builtins
- `builtins.baseNameOf`, `builtins.dirOf`: string and path manipulation.
  > v1: Search-first field choices and expression graph call nodes for these builtins.
  > v2: Static builtin call nodes with typed string and path argument fields, and derived result previews carrying provenance and state.
- `builtins.path`, `builtins.filterSource`: copy and filter source trees into the store.
  > v1: Expression graph call nodes with path argument slots and store-copy preview.
  > v2: Static builtin call nodes with path and filter argument slots, and store-copy previews as optional derived data with state.
- `builtins.pathExists`, `builtins.readDir`, `builtins.readFile`, `builtins.readFileType`, `builtins.hashFile`: filesystem reads that can trigger import from derivation.
  > v1: Expression graph call nodes with file path slots and optional IFD or purity badges.
  > v2: Static builtin call nodes with file path fields, and IFD effects or purity badges as optional derived states requiring explicit action.
- `builtins.findFile`: lookup path resolution.
  > v1: Expression graph call node resolving lookup path arguments through semantic enrichment.
  > v2: Static builtin call node whose lookup path argument resolves through runtime search path context with provenance and visible state, not semantic enrichment.
- `builtins.storePath`: refer to an existing store path.
  > v1: Expression graph call node with a store path chip.
  > v2: Static builtin call node with a store path field whose existence and validity are optional derived data with state.
- `builtins.toPath`: legacy string-to-path conversion.
  > v1: Expression graph call node with a legacy string argument and path result preview.
  > v2: Static builtin call node with a legacy string field and a path result preview as optional derived data with state.
- Visual: call nodes with typed path arguments, doc popovers, and IFD or purity badges where relevant.

## Editor representation notes
- Provide path autocomplete from the current file's directory, including `../` and `./` suggestions.
- Render lookup paths as source links, not plain strings.
- Mark paths that will be copied into the store before the user commits an edit.
- Show base-directory resolution for every relative path literal.
