# Nix Visual Editor: v1 Draft Design

Status: draft for discussion.

This design is based on the current proposed direction recorded in `DRAFT.md`, the options in `visualization options.md`, and the component enumeration under `docs/components/`.

## 1. Goals and constraints

### 1.1 Product goal

Provide a visual code editor for Nix, with flakes assumed, that can replace a general text editor for Nix repositories.

### 1.2 Core constraints

- Open a git repository or flake directly.
- Edit the real `.nix` files in place.
- Use no separate document format.
- Use no manual save step.
- Preserve round-trip stability: views must not rewrite files, and edits must produce minimal, predictable text changes.
- Support drag-and-drop as a primary interaction.
- Stay modular: the core language model, view layer, library schemas, and tooling integrations can grow independently.
- Dragging a file from the file browser into the canvas creates a relative path reference for that file.
- Show which inputs, bindings, module arguments, and references are available in the current file and scope.
- Free-text fields begin as search boxes showing known valid choices for the position where such choices can be discovered.

### 1.3 Foundation assumptions

- Flakes are enabled.
- `rnix` is the parser and lossless concrete syntax tree source.
- `nixd` and other Nix tooling provide optional semantic enrichment.
- Evaluation-based information is optional enrichment and is never required for basic viewing or editing.
- The Nix files remain canonical. No editor metadata, comments, or layout data are injected into `.nix` files.

## 2. Design principles

1. **Files are the source of truth.** The editor operates on the repository files, not on a private document store.
2. **Lossless concrete syntax.** Every view is derived from a lossless CST that preserves whitespace, comments, and source ranges.
3. **View operations are byte-neutral.** Looking at, navigating, searching, collapsing, zooming, or rearranging the canvas must not change file bytes.
4. **Edits are minimal splices.** Visual actions translate into targeted text edits against source ranges. Whole-file regeneration is not the normal edit path.
5. **Syntax defines structure first.** Attribute set containment and leaf detection are based on syntax. `nixd`, evaluation, and catalogs enrich metadata but do not decide basic containment.
6. **One document, multiple views.** The containment flowchart, leaf panels, expression graph, file overview, and raw text view describe the same underlying files and edits.
7. **Semantics are asynchronous and optional.** Language-server and evaluation results arrive later, can be partial, can become stale, and must have explicit states in the UI.
8. **Library knowledge is schema-driven.** Domain-specific UI comes from versioned library schemas tied to pinned flake inputs or documented option metadata, not from hardcoded assumptions about Nix syntax.
9. **Raw source stays reachable.** Any construct a visual view cannot represent remains editable as source text.

## 3. System overview

### 3.1 Layers

```
Nix files in repository (source of truth)
                |
        Lossless CST layer (rnix)
                |
        Structural model (attrsets, leaf panels, attrpaths)
                |
        Expression graph (functional expressions and references)
                |
        Semantic enrichment layer (nixd, catalogs, optional evaluation)
                |
        Views: containment flowchart, leaf panels, expression graph,
               file overview, raw text
                |
        Edit engine: minimal text splices, reparse, stable identity
                |
        Files on disk
```

### 3.2 Layer responsibilities

| Layer | Responsibility |
|-------|----------------|
| File and CST layer | Parse files with rnix, retain all trivia and exact ranges, expose error recovery |
| Structural model | Build attrset containers, virtual attrpath nodes, leaf attribute sets, and field rows |
| Expression graph | Model non-attrset expressions, function calls, scopes, references, and data dependencies |
| File overview | Model file-level and flake-level connections with typed edges |
| Semantic layer | Query nixd, pinned catalogs, and optional evaluation for option types, function hints, definitions, references, and search choices |
| Edit engine | Convert visual actions into minimal text edits, reparse, update node identity, track undo |
| Views and interaction | Render flowchart, panels, graph, overview, and source; handle drag-and-drop and search-first fields |

## 4. Source model and edit engine

### 4.1 Canonical document

Each open `.nix` file has one canonical document state:

- Raw text bytes.
- rnix CST with source ranges and error nodes.
- Derived structural and expression models.
- Edit history for undo and redo.

Views do not own separate copies of content. They observe the same document and issue edits through the edit engine.

### 4.2 Edit transactions

- Each visual action produces one or more text splices against source ranges.
- The editor reparses the affected file after each committed spliceset.
- Derived models are recomputed incrementally where possible.
- Undo and redo operate on the sequence of text edits and reparses.
- Selection and focus are restored by stable node identity after reparse.

### 4.3 Stability requirements

The edit engine must preserve:

- Attribute order.
- Original formatting and whitespace.
- Leading, trailing, and inline comments.
- Attribute-path style, for example `a.b = 1;` versus `a = { b = 1; };`.
- Quote style and string form.
- Indented-string indentation and content.
- Required parentheses.
- Redundant parentheses unless the user explicitly changes them.
- Existing line endings and trailing newline behavior.

### 4.4 No manual save

- There is no explicit save command in the interaction model.
- Persistence is driven by edit transactions and debouncing.
- The exact write timing policy is an open question: write on every committed gesture, write on every keystroke, or write only when the document parses.
- Concurrency with external edits, formatters, watchers, git operations, crash recovery, and invalid intermediate syntax must be handled by the persistence subsystem.

### 4.5 Node identity

- Source ranges change after every edit.
- Stable identity uses attribute paths and structural anchors where available.
- Dynamic keys, duplicate keys, and repeated syntactically identical expressions fall back to source-range anchors or parent chains.
- View-only state such as selection, collapse, and focus is keyed to stable identity, not pixel position or AST index.

### 4.6 Layout state

- Layout positions are view state, not source metadata.
- No layout, node positions, or view hints are written into `.nix` files.
- Deterministic auto-layout is the default candidate.
- Persistence of user-arranged node positions is an open question with three options: automatic layout only, local user cache, or sidecar layout files.

## 5. Structural attrset model

### 5.1 Containers

- Every literal attribute set node is a container.
- This applies wherever the literal appears: top level, binding value, function argument, list element, `let` body, conditional branch, and function return.
- Containers are connected in a containment tree or flowchart.
- Cross-references between sibling or external nodes are drawn as reference edges, distinct from containment.

### 5.2 Virtual attribute-path containers

- `a.b.c = 1;` is represented as one binding with an attribute path.
- The structural model builds virtual containers from attribute path prefixes.
- `{ a.b = 1; a.c = 2; }` and `{ a = { b = 1; c = 2; }; }` produce the same semantic tree shape.
- Edits through a virtual container preserve the original syntax style unless the user explicitly requests a conversion.
- Duplicate keys, dynamic keys, and `inherit` entries are represented explicitly rather than forced into ordinary key/value rows.

### 5.3 Leaf detection

Draft v1 rule:

- A container is a leaf when none of its direct values are literal attribute set nodes.
- A leaf renders as a field panel instead of further attribute set containers.
- Non-literal values inside a leaf render as expression graph nodes or typed field widgets.

Known boundaries:

- `lib.mkIf cond { ... }`, `lib.mkMerge [ ... ]`, `if ... then { ... } else { ... }`, `let ... in { ... }`, `optionalAttrs`, `mapAttrs`, `genAttrs`, `import`, and `config` references are expression nodes that may contain or resolve to containers.
- Evaluation-based leaf detection is not the default because evaluation is uncertain, slow, and can depend on purity, IFD, and changing inputs.

### 5.4 Attribute row kinds

Each attribute row in a container has an explicit kind:

- Scalar or expression value.
- Nested container value.
- Virtual container row from mapped attribute paths.
- `inherit name;` row.
- `inherit (source) name;` row.
- Dynamic name `${expr}` row.
- Duplicate key row, shown as an error state.
- Conditional or wrapped value, represented by its expression node or wrapper node.

### 5.5 Leaf panels

A leaf panel shows fields derived from:

- Module option metadata when the leaf is in a module declaration or configuration context.
- Library schema when the leaf matches a known library shape.
- Literal value kind when the value is a literal.
- Generic expression row when no schema is known.

Panels do not assume every leaf attribute set is a module. The same panel mechanism serves derivation arguments, option declarations, package metadata, flake schemas, and plain data.

### 5.6 Lists of attribute sets

- Lists that contain literal attribute sets require a list connector.
- The list connector can attach multiple child containers.
- Conditional inclusion and `lib.mkMerge` lists add wrapper or merge context around child containers.
- Whether list child attrsets are traversed by the structural view or kept inside expression nodes is an open design choice.

## 6. Expression graph model

### 6.1 Scope

The expression graph represents functional and computed constructs that are not pure attrset containment:

- Literals and constant values.
- Variable references and selections.
- Lambdas and function application.
- Calls to builtins and library functions.
- Lists.
- `let`, `with`, `if`, `assert`.
- Operators and pipe operators.
- `import` and path expressions.
- Attribute set literals as references to containers.
- Coercion and string interpolation.

### 6.2 Node and edge types

Proposed node kinds:

- Literal node.
- Reference node.
- Selection node.
- Function node.
- Application node.
- Operator node.
- Conditional node.
- Assertion node.
- Binding scope node for `let` and `rec`.
- `with` scope node.
- List node.
- Attribute set container reference.
- Import node.
- Fixed-point node for `rec`, module `config`, and overlays.
- Dynamic or open node for expressions whose structure is unknown.

Proposed edge classes, visually distinct:

- Data dependency.
- Scope or reference resolution.
- Containment or membership.
- Import or file reference.
- Build dependency, when enrichment provides derivation links.
- Fixed-point or recursive reference.

### 6.3 Functions and inputs

- Set-pattern lambdas expose named parameters, defaults, optional markers, ellipsis, and the `@` binding.
- `builtins.functionArgs` and static analysis provide parameter names and default presence.
- Plain identifier lambdas expose parameter names but no static contract about expected value or attributes.
- Curried functions are represented as chained application or as a function node with ordered argument slots.
- Module functions and flake-parts perSystem functions use their known module argument sets when the module context is known.
- Function values returned by dynamic expressions remain open nodes with raw source fallback.

### 6.4 Fixed points and cycles

- `rec` attribute sets, `let` bindings, module `config` references, overlay `final: prev:` functions, and circular flake inputs use dedicated fixed-point or reference semantics.
- Legal fixed points must be visually distinct from invalid infinite recursion.
- Generic graph layout must not treat all cycles as errors.

### 6.5 Open scope and dynamic constructs

- `with` adds an open dynamic scope node.
- Dynamic attribute names and dynamic selection are open-key nodes.
- `__functor` callable sets are represented as callable values.
- Overloaded operators and coercion protocols show resolved meaning when known and an open meaning otherwise.
- Computed imports and import-from-derivation are explicit dynamic or IFD nodes.

## 7. File overview model

### 7.1 Node types

- Nix file.
- Directory, including directory import resolving to `default.nix`.
- Root flake and nested flakes.
- Flake input node, including lock node references.
- External input, channel, registry entry, or store path.
- Non-Nix data file referenced by configuration.
- Encrypted secret file shown as an opaque reference.
- Template and standalone entry point.

### 7.2 Edge types

- Import edge: `import ./file.nix`.
- Module inclusion edge: `imports = [ ./module.nix ]`, module lists in system configurations, flake-parts module imports.
- Path data edge: path literals stored or read as data, including config templates and secret file references.
- Flake input edge: input declaration, `follows`, lock resolution, local path input.
- Package source edge: `src`, `callPackage`, path-based package arguments.
- Semantic reference edge: `config` or option references resolved across files.

### 7.3 Sources

- Static rnix scan for literal paths, literal imports, module lists, and flake declarations.
- Lock file parsing for flake input topology.
- `nixd` for definitions and references where available.
- Optional evaluation or catalog indexing for semantic references.
- Dynamic imports and computed paths are marked unresolved rather than guessed.

### 7.4 Scale and navigation

- Multiple repository roots can exist.
- Disconnected files and unreachable modules are shown separately from reachable graph components.
- Edge filters, focus mode on a selected file, depth limits, and clustering are required for large repositories.
- Overview nodes for directories and external items have no writable source location.

## 8. Semantic model and tooling

### 8.1 `rnix`

- Provides lossless CST, source ranges, trivia, and error recovery.
- Supports fast structural parsing on every edit.
- Provides no evaluation, type inference, scope resolution, or option metadata.

### 8.2 `nixd` and language servers

- Provide completion, definitions, hover, references, diagnostics, and option or package metadata where configured.
- Run asynchronously and can be partial or stale.
- Project configuration must identify the flake, module system, and Nixpkgs source.
- Broken syntax during editing can reduce or disable semantic responses.
- Results are attached to nodes when available and surfaced with loading, stale, and error states.

### 8.3 Evaluation and catalogs

- Module evaluation can expose option declarations, types, defaults, and descriptions.
- Package sets expose attribute names and metadata.
- Library catalogs expose schemas for flake-parts, wrapper-modules, home-manager, nix-darwin, devenv, sops-nix, agenix, disko, impermanence, treefmt-nix, pre-commit-hooks, colmena, and other supported libraries.
- Catalogs and evaluation results are versioned against pinned flake inputs.
- Evaluation may require network, may trigger IFD, may fail under pure evaluation, and must be cancellable.
- Evaluation and catalogs never gate basic parsing, viewing, or editing.

### 8.4 Scope and input discovery

Available names are collected from:

- Lexical scope from `let`, `rec`, function parameters, and module function parameters.
- Builtins and global names.
- Module arguments such as `config`, `options`, `lib`, `pkgs`, `inputs`, `specialArgs`, and perSystem arguments.
- Flake inputs and `self`.
- `with` dynamic scope, marked as open or uncertain.
- Imported bindings and local options when indexed.

## 9. Leaf panels and search-first fields

### 9.1 Field states

Every field exposes a state:

- Known literal kind with direct editor.
- Known schema type with searchable choices.
- Known reference target with link or reference picker.
- Open expression with expression graph or raw source editor.
- Loading semantic info.
- Partial or stale semantic info.
- Error or unresolved value.

### 9.2 Search behavior

- Search results can include bindings in scope, builtins, library functions, option paths, package attributes, enum values, file paths, flake inputs, module arguments, and library catalog entries.
- Search must be scoped by module class, system, overlays, imports, and special arguments where relevant.
- Closed sets are searchable; open-ended text fields such as descriptions, scripts, regexes, URLs, hashes, and arbitrary expressions retain a raw input mode.
- Search never blocks editing. A raw expression or text fallback is always available.

### 9.3 File drag-and-drop

- Dropping a file creates a path literal relative to the current source file's directory.
- Dropping onto a path slot creates a path value.
- Dropping onto a string or interpolation slot offers path interpolation or string literal options.
- Dropping onto a list or attribute value slot follows the target slot semantics.
- Flake path inputs respect the same-tree restriction.
- Dropped directories and missing files are handled explicitly.

## 10. Comments

### 10.1 Model

- Comments are CST trivia, not a separate metadata store.
- A node comment is a leading comment block attached to a source-anchored node.
- The visual view shows the comment above the node.
- The source view shows the same comment above the node's source text.
- Editing a comment updates only the comment token range.

### 10.2 Placement

- Comments are supported on source-anchored nodes with a valid line position: bindings, fields, list elements, lambda expressions, expressions in valid whitespace positions, and similar constructs.
- Comments are not inserted inside string literals or indented-string content as Nix comments.
- Line comments `#` support arbitrary text.
- Block comments `/* */` do not nest and cannot contain `*/`.
- Multi-line comment encoding must preserve user text and round-trip exactly.
- Nodes without a single source span, including virtual containers, merged option nodes, per-system instances, edges, directories, and external overview nodes, have no comment anchor. Their comment behavior is an open question.

### 10.3 Lifecycle

- Moving a node moves its attached comment block.
- Deleting a node requires an explicit policy for attached comments rather than silent loss.
- Regenerating node source must emit attached comments.
- Existing file comments are attached by deterministic heuristics only where unambiguous; section comments and commented-out code remain plain source comments.
- External formatters may move comments and change attachment spans.

## 11. Views and interaction

### 11.1 Views

- **Containment view**: attrset containers as a tree or flowchart; leaf containers open as field panels.
- **Expression graph view**: functional expressions and references as nodes and typed edges.
- **File overview**: repository and flake file connection graph.
- **Raw text view**: the canonical source, always available and always synchronized.
- **Inspector**: attribute metadata, option type, scope, references, diagnostics, semantic state.

### 11.2 Interactions

- Drag from palette or search results to create nodes, fields, or expressions.
- Drag files from the file browser into path or value slots.
- Drag to connect expression pins and references.
- Drag to reorder fields and list elements while preserving source order semantics.
- Keyboard insertion and search-first placement are required alongside pointer drag.
- Navigation includes go to definition, find references, open file, focus in overview, and reveal in raw text.

### 11.3 Modular UI

- Core language nodes and panels are built in.
- Library modules contribute schemas for panels, search catalogs, validation, and specialized nodes.
- Schemas are selected from the active pinned inputs and loaded lazily.
- Unknown libraries and plain Nix files still work with generic attrset and expression views.

## 12. Module and library support

### 12.1 Module system

- Module function headers expose module arguments and support set-pattern defaults and ellipsis.
- `imports`, `options`, `config`, `_module.args`, and `specialArgs` are represented structurally.
- `mkOption`, `mkEnableOption`, and library option helpers expose option declarations and metadata.
- `mkIf`, `mkMerge`, `mkDefault`, `mkForce`, `mkOverride`, and ordering helpers are wrapper nodes or definition annotations, not flattened into plain fields.
- Multiple definitions of one option across files are a semantic view outside a single file tree.

### 12.2 Flakes

- `flake.nix` top-level fields are schema-aware.
- `outputs` is a function node whose return value feeds the flake output structure.
- Inputs, `follows`, lock entries, and local path inputs appear in the file overview and input editor.
- Standard flake outputs carry shape hints and validation states.
- flake-parts and flake-utils are supported through library schemas, including systems, `perSystem`, transposition, and `eachSystem`.

### 12.3 Library schemas

- Each supported library provides schema definitions for its option sets, node types, search entries, and validation.
- Schema version compatibility is tied to the pinned input version.
- Library-specific ordering and DAG structures, such as wrapper-module overrides, build commands, devenv tasks, and disko device trees, use specialized schema nodes rather than generic attribute rows.

## 13. Round-trip invariants and validation

### 13.1 Invariants

- Viewing and navigation produce no file byte changes.
- Undo after a single edit restores original bytes.
- Attribute order is unchanged unless explicitly edited.
- Comments are preserved across unrelated edits.
- Existing formatting is unchanged outside edited ranges.
- Parse and re-emit without edits is byte-identical.
- No editor metadata is written into `.nix` files.
- The editor never runs formatters implicitly.

### 13.2 Validation targets

- Golden corpus of real flake, module, derivation, overlay, and library files.
- Round-trip tests for comments, attribute paths, indented strings, escapes, and parentheses.
- Edit undo identity tests.
- Tests for leaf transitions, virtual container insertion, and deletion.
- Tests for parse error recovery and partial syntax.
- Tests for external edits and formatter changes.
- Tests for tooling latency, stale results, and evaluation failures.

## 14. Open questions

- Syntactic containment only, or evaluation-assisted containment with cached results and fallback.
- Exact leaf rule for wrappers such as `mkIf`, `mkMerge`, `mkOverride`, `optionalAttrs`, `mapAttrs`, and `genAttrs`.
- Whether list elements that are attribute sets expand as child containers or stay inside expression nodes.
- Per-file structural tree only, or per-file tree plus a project-wide semantic option tree.
- Schema source and precedence for leaf panels: generic fields, nixd, library catalogs, evaluation.
- Which file overview edge types are shown by default and how semantic references are layered.
- Persistence write policy for no-save mode and behavior when syntax is invalid.
- Reconciliation policy for external edits, formatters, git operations, and watcher loops.
- Crash recovery and durable edit history.
- Persistence of drag layout and collapse state.
- Comment support for virtual, merged, per-system, and overview nodes.
- Comment attachment rules for existing comments and deletion behavior.
- Minimal Nix generation rules for graph edits, including precedence, parentheses, and comment movement.
- Behavior and limits of search-first fields for open sets and unknown schemas.
- Extent and placement of raw text fallback.
- Versioning and distribution model for library schemas and option catalogs.
