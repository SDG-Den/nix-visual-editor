# Nix Visual Editor Design Draft

Working draft. No implementation decisions are final.

## Goal

Build a visual code editor specifically for Nix, with flakes assumed to be in use.

Primary constraints:

- Open a git repository or flake directly, replacing the role of a text editor such as VS Code.
- Edit the real `.nix` files in place. There is no separate document format or save step.
- Round-trip stability is required: viewing must not rewrite files, and edits must produce minimal, predictable text changes.
- Drag-and-drop is a primary interaction.
- The editor must be modular.
- Dragging a file from the file browser into the canvas creates a relative path reference for that file.
- The editor must clearly show which inputs and references are available in the current file and scope.
- Free-text fields should start as search boxes that show known valid choices for that position where such choices are discoverable.

## Repository state

- `README.md`: project description.
- `LICENSE`.
- `visualization options.md`: initial visualization style list and wants.
- `docs/components/`: 35 markdown files enumerating Nix language components and common Nix libraries.

### Core component docs

- `docs/components/identifiers-and-keywords.md`
- `docs/components/literals-and-types.md`
- `docs/components/strings-and-interpolation.md`
- `docs/components/paths-and-lookup.md`
- `docs/components/collections.md`
- `docs/components/functions.md`
- `docs/components/bindings-and-scope.md`
- `docs/components/expressions-and-operators.md`
- `docs/components/builtins.md`
- `docs/components/coercion-and-context.md`
- `docs/components/derivations.md`
- `docs/components/evaluation-and-imports.md`
- `docs/components/flakes.md`
- `docs/components/flake-inputs.md`
- `docs/components/flake-outputs.md`
- `docs/components/modules.md`
- `docs/components/types-library.md`
- `docs/components/lib.md`
- `docs/components/packages-and-overlays.md`
- `docs/components/comments-and-formatting.md`
- `docs/components/experimental-features.md`

### Library component docs

- `docs/components/flake-parts.md`
- `docs/components/flake-utils.md`
- `docs/components/nix-wrapper-modules.md`
- `docs/components/home-manager.md`
- `docs/components/nix-darwin.md`
- `docs/components/devenv.md`
- `docs/components/sops-nix.md`
- `docs/components/agenix.md`
- `docs/components/disko.md`
- `docs/components/impermanence.md`
- `docs/components/treefmt-nix.md`
- `docs/components/pre-commit-hooks.md`
- `docs/components/colmena.md`
- `docs/components/nixos-generators.md`

## Visualization options considered

### Block-based

Scratch-like expression blocks and nested containers.

Strengths:

- Nesting makes expression structure explicit.
- Drag-and-drop is natural.
- Typed sockets reduce syntax errors.
- Library-specific blocks are easy to discover.

Weaknesses:

- Nix is expression-oriented, not statement-sequenced; a stack model implies execution order.
- Large attribute sets and module configs become very tall or wide.
- Multi-line strings, shell scripts, and indented strings need embedded text editors.
- High-arity constructs such as derivations, module options, and library DSLs need many specialized blocks.
- `with`, dynamic attributes, recursion, and coercion protocols resist static block shape.

### Node graph / dataflow

Nodes with typed input and output pins connected by data wires, similar to Blueprints.

Strengths:

- Closest match to Nix's functional data dependency model.
- Good for flake input graphs, module contributions, overlays, package dependencies, wrapper-module override chains, devenv tasks, and other graphs.
- Typed pins support validation and input visibility.
- Subgraphs provide modularity.

Weaknesses:

- Nix configuration is mostly nested data, not pipelines. A fully wired model per attribute explodes for large attrsets.
- Higher-order functions, currying, partial application, and module fixed points need special conventions.
- Graph layout is unstable across edits and hard to diff in git.
- Laziness and evaluation order can be misread from wires.
- Comments lose inline placement.
- Large graphs need collapsing, subgraphs, and virtualization.

### Flowchart / diagram

Boxes and arrows for architecture and connections.

Strengths:

- Best for high-level architecture and repository-wide relationships.
- Natural for flake topology, module imports, dependency graphs, disk layouts, deployment targets, and task flows.
- Useful for navigation and documentation.

Weaknesses:

- Not expressive enough as the primary source-editing surface for Nix syntax.
- Flowchart arrows imply control flow and sequence, while Nix is declarative and lazy.
- Does not represent operators, interpolation, attrset keys, and currying without turning into a node graph.

### State machines

Not a candidate for the core editor.

- Nix values are immutable and evaluation is lazy.
- Configuration is declarative; there are no runtime states or transitions.
- `if` is value selection, `assert` aborts evaluation, module merging is a fixed point.
- State machines could only describe external runtime lifecycles such as build phases, activation generations, or deployment status, which are separate from source representation.

## Current proposed direction

A hybrid model:

1. **Flowchart/tree representation for nested attrsets.**
   - Top-level attribute sets act as parents.
   - Nested attribute sets are connected as containers.
   - Descend only until a leaf attribute set whose direct values are not themselves attribute sets.
   - Render a leaf attribute set as a single module-style options block or field panel.
   - Use `rnix`, `nixd`, and other Nix tooling to determine structure, option names, and function input shapes where possible.

2. **Node graph representation for functional programming.**
   - Expressions, function calls, `let`, `with`, conditionals, operators, interpolation, and references use dataflow and scope links.
   - Attrset containers and expression nodes interleave recursively.
   - Attribute set literals inside function arguments, lists, conditionals, or `let` bodies are still containers attached to expression nodes.

3. **Flowchart representation for repository overview.**
   - Overview shows how files connect to each other.
   - Proposed edge classes: imports and module inclusion, path references, flake inputs and lock relationships, package source paths, semantic cross-file references, and data or secret file references.

4. **Node-attached comments.**
   - Users can add comments to nodes.
   - Comments appear above the node in the visual view.
   - Comments are emitted above the node's source text in the generated or edited Nix content.

## Leaf-panel threshold

The current rule is syntactic first:

- Every literal attribute set node is a container.
- A container is a leaf when its direct values are not literal attribute sets.
- Leaf panels display fields and values as structured rows instead of further graph nodes.

Key findings:

- **Syntactic versus semantic nesting**
  - `lib.mkIf cond { ... }`, `lib.mkMerge [ ... ]`, `if cond then { ... } else { ... }`, `let ... in { ... }`, `mapAttrs`, `genAttrs`, `optionalAttrs`, `import`, and `config` references hide or wrap attrsets.
  - Evaluation-based shape detection can be slow, incomplete, impure, or affected by IFD and changing inputs.
  - A stable structural rule should depend on syntax; evaluation and `nixd` should enrich metadata, not decide basic containment.

- **Flat attribute paths**
  - `a.b.c = 1;` is one binding with an attrpath, not nested attrset literals.
  - `{ a.b = 1; a.c = 2; }` and `{ a = { b = 1; c = 2; }; }` describe the same semantic tree with different concrete syntax.
  - Virtual containers built from path prefixes must preserve the original flat or nested style on edit.
  - Duplicate keys, dynamic keys, `inherit`, and `rec` need special row handling.

- **Leaf transitions during editing**
  - Adding a nested attribute splits a leaf into a container.
  - Removing the last nested child collapses a container back into a leaf.
  - Selection, focus, collapse state, and scroll must survive reparse and restructuring.

- **Leaf panels are not always module options**
  - Attribute sets also appear as `derivation` arguments, `mkOption` arguments, `mkDerivation` attributes, flake schemas, library configuration, and plain data.
  - Panels need a context-aware schema source: module option metadata, library schema, literal value kind, or a generic key/value editor.
  - Search-first fields only work where a schema or closed set exists.

- **Lists of attribute sets**
  - Lists can contain attribute sets in `modules`, `imports`, `mkMerge`, and other structures.
  - If list children are traversed, a list node must connect multiple child containers.
  - If not traversed, nested structure remains hidden inside expression nodes.

## Functional node graph

Proposed role:

- Represent functional expressions and data dependencies.
- Cross the boundary with attrset containers in both directions.
- Render attrset containers inside call arguments, conditionals, `let` bodies, and list elements.
- Display scope and available inputs as sources or wires.

Key findings:

- **Boundaries are recursive**: expressions contain attrset literals, attrset literals contain expressions, functions return attrsets, lists contain attrsets.
- **Root may be a function**: `outputs = inputs: { ... };` and flake-parts `perSystem` return attribute sets inside lambdas.
- **Fixed points and cycles**: `rec`, `let`, module `config` self-reference, overlays `final: prev:`, and flake input cycles must be distinguished from invalid infinite recursion.
- **Open scope**: `with`, dynamic attribute keys, dynamic selection, `__functor`, computed imports, IFD, and overloaded `+` require dynamic or open pins and raw expression fallback.
- **Per-file versus project view**: per-file syntax trees differ from the merged option tree across modules.
- **System parameterization**: flake-parts `perSystem`, transposition, and flake-utils `eachSystem` instantiate one source tree for multiple systems.
- **Library shapes**: wrapper-modules build DAGs, disko recursive device trees, sops placeholder links, pre-commit hook wiring, devenv tasks, and colmena node references need schema-aware nodes or panels beyond generic attrsets.

## Tooling roles and limits

### `rnix`

- Lossless concrete syntax tree with source ranges.
- Preserves comments and whitespace, enabling minimal text edits.
- Provides error recovery for invalid or partial input.
- Does not resolve scope, types, options, or evaluation.

### `nixd` and language-server tooling

- Can provide completions, definitions, hover information, references, and option and package metadata where project configuration and evaluation allow.
- Helpful for attribute-set keys, module option paths, function input hints, package attributes, and cross-file references.
- Asynchronous, project-dependent, and not a static type checker.
- Results can be partial or stale during editing, for dynamic code, for unimported modules, and for custom library systems.
- Evaluation-backed features can be expensive, fail on incomplete syntax, and interact with purity, IFD, and network access.

### Static analysis and catalogs

- Static scan of the repository provides imports, path references, attrpaths, declarations, and flake inputs.
- Pinned input catalogs provide option metadata, types, package attributes, formatters, hooks, services, languages, and library schemas.
- Catalog data must be versioned against the active flake inputs.
- Caches must be invalidated when inputs, overlays, or imports change.

### Consequences for search-first fields

- Closed or typed sets are searchable: booleans, enums, types, option paths, system names, builtin names, library functions, package attributes, formatters, hooks, services, languages, licenses, maintainers, phases, derivation attributes, and file paths.
- Open sets are not exhaustively searchable: arbitrary expressions, local identifiers under `with`, dynamic keys, function values, overloaded operators, URLs, hashes, descriptions, script bodies, regexes, and values produced by imports or IFD.
- A plain lambda exposes parameter names syntactically, but `builtins.functionArgs` returns no contract for it; expected value types and attribute fields are unknown.
- `builtins.functionArgs` reports set-pattern parameters and whether defaults exist, but not the type or value of defaults.
- Search succeeds for known module and library contexts only when module class, system, overlays, and `specialArgs` are known.

## Repository overview flowchart

Proposed role: show how files connect across the repository or flake.

Potential node types:

- Nix files, directories, root flake, nested flakes, templates, standalone entry points.
- Flake inputs and lock nodes.
- Non-Nix data files referenced by configuration.
- Encrypted secret files as opaque references without content reads.
- External inputs, channels, registry entries, and store paths.

Potential edge types:

- Import and module inclusion.
- Module list inclusion such as `nixosSystem { modules = ...; }`.
- Path data reference such as `src`, `readFile`, `sopsFile`, or agenix `file`.
- Flake input and `follows` relationship.
- Package source path and `callPackage` reference.
- Semantic option or `config` reference across files.

Key findings:

- rnix plus repository scan can resolve literal paths, literal `import`, literal module lists, and flake declarations.
- Computed imports, conditional imports, `builtins.readDir` driven loading, overlays, option references, and IFD require semantic analysis or remain unresolved.
- Edge types must be visually distinct; imports, data paths, and semantic option references are different relationships.
- Large module graphs require filtering, clustering, focus mode, depth limits, and edge-type toggles.
- Repositories can contain multiple roots and disconnected files.
- Semantic cross-file references can be dense and unstable, especially module option contributions.
- Overview nodes for directories and external items have no writable source location.

## Direct file editing and round-trip stability

The Nix files are the source of truth.

### Stability requirements

- View operations must be byte-neutral: open, pan, zoom, collapse, search, inspect, selection, and layout.
- Edits are minimal text splices against source ranges.
- Do not regenerate or pretty-print whole files for visual edits.
- Preserve comments, attribute order, attrpath style, quote style, parentheses, whitespace, and indented-string content.
- Keep existing attribute order in source unless the user explicitly reorders.
- Preserve or explicitly decide behavior for redundant parentheses, empty containers, single-line versus multi-line style, and trailing newlines.
- Indented strings require whitespace-safe editing; panel edits must not retab or dedent content.

### Identity and undo

- Source ranges change after every edit; node identity needs attribute paths, stable anchors, and span fallback for dynamic or duplicate keys.
- Undo and redo should operate on text edits and reparse.
- Selection, focus, and collapsed state must survive reparse.

### No separate save

Open questions and hazards:

- Write on every committed gesture with debounce, write on every keystroke, or write only when syntax is valid.
- Partial edits create invalid syntax; rnix error recovery can represent it, but external watchers, builders, and formatters may see invalid files.
- External changes from git checkout, branch switches, formatters, or other editors must be watched and reconciled, not overwritten.
- Formatters running on file change can create feedback loops with editor writes.
- Atomic replace versus in-place writes affects watchers, permissions, symlinks, mtime, and git status.
- Crash recovery needs durable edit history when there is no save boundary.
- Frequent writes create working-tree noise and may retrigger tools.

### Layout state

Node graphs need positions. Storing layout in `.nix` files breaks clean source and round-trip stability.

Options:

- Deterministic auto-layout from structure, with drag used for insertion or connection.
- Per-user local view cache.
- Sidecar layout files, which add repository state and merge conflict potential.

## Node comments

Proposed behavior:

- User adds a comment to a node.
- Comment appears above the node in the visual view.
- Comment is written above the node's content in the Nix source.

Findings:

- Nix comments are trivia in the lossless CST: `#` line comments and `/* */` block comments.
- Line comments can hold arbitrary text; block comments cannot contain `*/` and do not nest.
- Comments cannot be inserted inside string or indented-string content as Nix comments.
- Not every syntax node has a valid line position for a comment; expressions without their own line or whitespace slot need a defined placement rule.
- Leading comments may be documentation, section headers, or commented-out code; attachment to nodes is heuristic.
- Blank lines often separate section comments from binding comments.
- Trailing same-line comments attach to that line's node.
- Moving a node must move its attached comment and preserve whitespace conventions.
- Deleting a node must define whether comments are removed, kept, or confirmed.
- Regenerating node text must emit attached comments or data is lost.
- External formatters can move comments and change attachment spans.
- Visual comment editors and raw text editing must operate on the same CST trivia.
- Virtual nodes, merged nodes, per-system instances, edges, directories, and external nodes have no single source span; comments on them need an anchor policy or must be disallowed.
- Structured documentation fields such as `mkOption.description` remain separate from comments.

## Open design choices

These choices are not settled:

- Syntactic containment only, or evaluation-assisted containment with cached results and fallback.
- Exact rule for leaf detection when wrappers such as `mkIf`, `mkMerge`, `mkOverride`, `optionalAttrs`, `mapAttrs`, or `genAttrs` surround attribute sets.
- Per-file attribute tree only, or per-file tree plus a project-wide semantic option tree.
- Whether list elements that are attribute sets expand as child containers or remain inside expression nodes.
- Schema source for leaf panels: generic field editor, library catalogs, `nixd` option info, or layered selection.
- Scope and behavior of search-first fields for open sets and unknown schemas.
- Which file connection edge types appear by default in the overview and how they are styled.
- Whether semantic cross-file option references are included in the overview or kept in a separate layer.
- How `nixd` and evaluation are configured per module system, system, and flake input set, and how stale results are marked.
- Write timing for direct file edits and behavior for invalid intermediate syntax.
- Handling of external edits, formatters, watchers, and crash recovery.
- Persistence of drag layout and collapsed state.
- Comment support for virtual, merged, per-system, and overview nodes.
- Attachment rules for existing comments and behavior on node move or delete.
- Rule for minimal Nix code generation from graph edits, including parentheses, precedence, comments, and whitespace.
- Extent of raw text fallback for constructs the structural and graph views cannot represent.
- How library DSLs and their catalogs are versioned and shipped.
