# Nix Visual Editor: V2 Draft Design

Status: draft v2, revised after the V2 annotation audit and the UI stack decision.

This document supersedes `docs/design/v1/README.md`.

## 1. Purpose and constraints

The editor is a visual code editor for Nix with flakes assumed.

Core constraints:

- Open a git repository or flake directly.
- Edit repository `.nix` files in place.
- Use no separate document format and no manual save command.
- Preserve round-trip stability.
- Support drag-and-drop, including file drag that creates a relative path reference.
- Keep the model modular.
- Use the ojuny local UI convention: a Rust core with a GTK4 desktop UI that accesses the repository filesystem directly.
- Show available inputs, bindings, module arguments, and references in the current scope.
- Start fields as search-first selectors only where valid choices are knowable.

V2 adds strict object classes, cross-view projection rules, source anchors, field descriptors, provenance and state rules, library schema capabilities, action effect policies, comment ownership rules, ordering and fixed-point rules, and catalog authority rules.

## 2. Object and relation model

Every visual object has one class. Objects from different views are connected by explicit links, not merged into one object.

| Class | Meaning | Anchor | Editable | Comments |
|-------|---------|--------|----------|----------|
| SourceSyntaxNode | Literal syntax, binding, row, operator, lambda, list, attrset, path, string, import, call, wrapper | Exact span or spans | Yes, minimal splices | Only with a valid comment anchor |
| VirtualStructuralNode | Container or grouping derived from attribute path prefixes or other member rows | Compound member spans | Through member rows | No |
| ExpressionNode | Functional expression node in the expression graph | Source span when syntax-backed; none for synthetic nodes | Source-backed only | Only if source syntax with comment anchor |
| LeafPanel | Panel rendering the direct fields of a leaf attrset container | Derived from a source container | Through anchored field rows | No panel-level comments |
| FieldRow | One field row in a leaf panel or schema view | Source binding or field span when source-backed | Source-backed only | Yes when the row has a valid comment anchor |
| DerivedNode | Evaluated or semantic value, merge result, output, package, preview, lock freshness | None, plus contributor anchors | Read-only | No |
| CatalogEntry | Read-only builtin, option, type, formatter, hook, service, language, or library catalog item | Pinned catalog source and version | Read-only; selection inserts source via action | No |
| ExternalNode | External file, flake input, lock node, secret reference, device, registry entry, host value | None or path reference span | Read-only | No |
| Action | External command, edit action, formatter run, check, build, deployment, or tool invocation | Optional targets | Explicit user action only | No |
| Link | Relationship between objects: projection, containment, data, scope, reference, import, file overview edge, merge, fixed point, list connection, action target | Endpoints and kind | Not independently editable | No |
| ViewDecoration | Badge, indicator, warning, selection highlight, instance tag, state label | None | View state only | No |

Rules:

- A source construct may produce several view objects, each with one class, connected by projection links.
- An object never changes class based on the view that displays it.
- Links are relationships, not nodes. File overview edges, list connections, containment links, and projection links are all Link objects with visual styles.
- Catalog entries and external nodes are never editable leaf panels.
- Derived and synthetic objects carry provenance and state.
- Only source-backed objects with an anchor can be edited or receive comments.

## 3. Projection and cross-view relations

### 3.1 Projection link model

A projection link records how one object or relationship appears in another view.

Fields:

- `projectionId`: stable link identity.
- `source`: source syntax node, virtual node, derived node, external node, or catalog entry.
- `target`: node, edge, action, derived value, or view object.
- `kind`: projects-to, derives-from, contributes-to, mirrors-edge, evaluates-to, action-targets, instance-of, or contains.
- `view`: structural, expression, leaf panel, file overview, project semantic, inspector, or action layer.
- `sourceAnchors`: primary and contributing anchors.
- `provenance` and `state` for derived links.
- `versionKey` when semantic data is versioned.

Rules:

- One source construct has one primary source identity with its anchor. Additional semantic, file overview, and action objects link to that identity.
- A literal import produces a source expression call node and one file overview import edge that both link to the same import relationship. The relationship is not duplicated semantically.
- A computed expression such as `darwinSystem { ... }` produces a source call node with an attached literal attrset container, plus an optional derived flake output node linked to that source identity.
- A derived output such as `devShells.<system>.default` is a semantic node. Entering a shell or running a formatter is a separate Action that targets the derived node or its contributing source anchors.
- An Action that edits source must resolve its target to source anchors before editing. It cannot directly mutate a derived node.
- A derived node can have many contributing source anchors. Editing from the semantic view routes through an action that accepts one or more source targets and shows a preview.
- Comments attach only to the primary source object or source field row, never to projections, derived nodes, links, or views.

### 3.2 Identity and duplicate suppression

- Source identity: file path, anchor kind, structural path or role, and span fallback.
- Derived identity: semantic key plus version key, such as option path plus module context, or output key plus system plus lock hash.
- External identity: reference or path plus type.
- Action identity: action kind, tool, and resolved targets.
- A relationship shown in more than one view keeps one `projectionId`; views filter and style it differently.
- Reparse remaps source identities by structural key first and span fallback second.

## 4. Architecture, provenance, and state

### 4.1 Layers

| Layer | Responsibilities | Availability |
|-------|------------------|--------------|
| Document and CST | Buffer, rnix lossless CST, tokens, trivia, spans, parse errors, reparse | Always, synchronous |
| Static analysis | Scope links, attrpath trees, literal classification, static builtin recognition, literal imports and paths, literal option declarations, set-pattern parameters, static duplicate checks | Always, deterministic |
| Lock data | Parsed lock files, lock nodes, original and locked specs | When lock files exist |
| Project index | File graph, module graph, option declarations and definitions, cross-file references, flake inputs and outputs | Static first, semantic enrichment optional |
| Semantic enrichment | nixd completion, docs, references, option metadata, package suggestions | Optional, asynchronous, versioned |
| Library catalogs | Pinned schemas, option catalogs, formatter and hook catalogs, type and package metadata, ordering and fixed-point declarations | Optional, versioned |
| Evaluation | Option merge results, derivation values, artifact and preview values, package sets | Optional, explicit or configured, cancellable |
| Runtime and external context | Host devices, environment, external tool state, runtime help, limitations | Inspector only |
| Action layer | Commands, checks, builds, updates, deployments, formatter runs | Explicit actions only |
| Views | Structural, expression, leaf panels, file overview, project semantic, inspector, raw text, actions | Derived from the above |
| Edit engine | Minimal splices, reparse, stable identity, undo, persistence | Always |

### 4.2 Provenance and state

Every non-syntax fact carries:

- `source`: static analysis, lock file, nixd, catalog, evaluation, runtime, or external tool.
- `state`: loading, ready, partial, stale, unavailable, or error.
- `versionKey`: file hash, lock hash, tool version, catalog version, or module context key.
- `refresh`: explicit or configured refresh policy.
- `contributors`: source anchors or files that produced the fact.

Rules:

- Basic viewing, navigation, and editing depend only on CST and static analysis.
- No semantic or evaluation work runs per keystroke.
- Evaluation, IFD, network access, and store effects require an explicit action or enabled background policy.
- Stale or partial data is marked and never silently treated as current.
- Static builtins, global names, builtin call shapes, literal scope links, literal imports, literal paths, and set-pattern parameter names are not attributed to nixd or evaluation.
- Schema-backed views state their pinned catalog source and version. Missing or stale schema falls back to generic rows and raw source.
- Derived values are always read-only and carry source and state.

## 5. Source anchors, editability, and comments eligibility

### 5.1 Anchor kinds

- `SpanAnchor`: exact CST span for a source node, binding, field row, list element, or expression.
- `CompoundAnchor`: ordered member spans for virtual containers and other derived groupings.
- `ContributorAnchors`: one-to-many anchors attached to a derived node.
- `DerivedNoAnchor`: semantic or evaluated object with no direct writable span.
- `ExternalNoAnchor`: external item with no repository source anchor.
- `CommentAnchor`: a full-line leading trivia position immediately above a source-backed object.

### 5.2 Edit and comment rules

- Editable objects: source syntax nodes, virtual containers through member rows, leaf panels through field rows, and derived nodes only through explicit actions targeting source anchors.
- Non-editable objects: links, derived nodes, catalog entries, external nodes, view decorations, and actions.
- Comment-eligible objects: source-backed FieldRow and SourceSyntaxNode objects with a valid `commentAnchor`. This includes binding rows, field rows with line layout, list elements, lambda expressions, and expressions with a valid full-line whitespace position.
- A literal attrset container attached to a binding uses the binding row or standalone expression line as its comment anchor. It does not receive a second comment block when it shares a line with the binding.
- No comments on virtual containers, list connections, leaf panels as objects, derived nodes, semantic nodes, per-system instances, file overview nodes or edges, catalog entries, external nodes, or actions.
- Comments are leading trivia blocks directly above the anchored object with no blank line. Trailing comments are trailing trivia, not owned node comments.
- Nested `/*` inside a block comment is legal text; the block closes at the first `*/`. The editor may show a descriptive hint and offers line-comment rewriting as an explicit edit action, never an escape insertion.

## 6. Structural attrset model

### 6.1 Containers and leaves

- A literal attrset node is a container wherever it appears: binding value, call argument, list element, conditional branch, `let` body, default, interpolation, or function return.
- A virtual container is built from attribute path prefixes such as `a` and `a.b` in `a.b.c = 1;`.
- Virtual containers participate in leaf detection.
- A container is a leaf when it has no child container through a direct literal attrset value or a virtual prefix child.
- A literal attrset whose direct values are scalar or expression rows is a leaf. A literal attrset with a literal child attrset or virtual child container is not a leaf.
- A leaf panel renders a leaf container. Scalar or embedded fields are FieldRow objects, not LeafPanels.
- A field whose literal value is an attrset attaches that attrset as a child container. For example, `meta.description = { pre; post; };` creates a child container, not one leaf field.

### 6.2 Expressions and wrappers

- Calls, conditionals, `let`, `with`, `import`, `mkIf`, `mkMerge`, `optionalAttrs`, `mapAttrs`, `genAttrs`, and other computed expressions are expression nodes.
- Structure is not inferred through evaluation. A call returning an attrset remains an expression node unless a literal attrset argument, branch, or body is visible.
- A function call is separate from a literal attrset argument container. `derivation { ... }`, `mkOption { ... }`, `run { ... }`, and `homeManagerConfiguration { ... }` are call nodes linked to containers.
- Positional builders such as `writeText`, `writeScript`, `writeScriptBin`, `writeShellScript`, and `writeShellScriptBin` are call nodes with positional arguments. `writeTextFile` and `writeShellApplication` take literal attrset argument containers.
- Wrapper expressions preserve wrapped syntax. Wrapped literal attrset values attach as containers only when literal.

### 6.3 Attribute path, inherit, rec, and dynamic names

- Flat attribute path bindings keep flat source syntax. Editing through a virtual container never rewrites flat syntax to nested braces unless the user runs an explicit conversion action.
- `inherit x;` binds a lexical name. `inherit (source) a b;` contains a source expression and attribute selections. Both are inherit rows.
- `rec` is a container modifier with sibling scope links and fixed-point semantics.
- Dynamic keys are dynamic field rows with expression slots. Dynamic keys evaluating to `null` omit the attribute only in attrset key position.
- Dynamic selection such as `set.${name}` is a selection segment in an expression, not a key row, and has no null-omission behavior.
- Static duplicate key detection uses decoded equality for identifier and string keys. Collisions involving dynamic keys remain unknown until evaluation.
- Attribute set order has no semantic meaning. Source order is preserved for round-trip stability only. Attribute row reorder and generic sorting are not offered as semantic reorder controls.

### 6.4 Lists

- Literal lists are expression graph list nodes with ordered elements.
- Literal attrset elements attach to the list node as child containers through a list connection. A list connection is a Link, not an alternative element object, and cannot own comments.
- Scalar list fields in panels use ordered list field rows with element widgets. Lists of expressions or containers use list nodes with child containers.
- List order is semantic and editable only through explicit list reorder actions that preserve comments and source formatting.
- Nested container fields such as `meta.maintainers` records or `parentDirectory` attach as child containers, not flattened leaf fields.

### 6.5 External sets, catalogs, and interpolation

- `pkgs`, `lib`, `inputs.<flake>`, `wrappers`, and similar external sets are expression references, read-only catalog views, or library namespaces. They are not syntactic containers and do not receive leaf panels.
- Interpolation slots in strings, paths, and attribute names hold expression nodes or container references. Attribute key interpolation and dynamic selection are distinct.
- Coercion feedback, string context, and store-copy effects are derived overlays with provenance and state attached to the coercing expression or interpolation slot. They are not invented expression node kinds.
- A string that represents a path is distinct from a Nix path literal. Field descriptors preserve that distinction.

## 7. Field and value model

Every field is described by independent dimensions.

### 7.1 Dimensions

- `valueKind`: bool, int, float, string, stringPath, nixPath, url, regex, hash, enum, version, list of element kind, attrset map, submodule, packageRef, optionPath, flakeRef, systemString, unitString, externalHostValue, expression, function, structuredDAG, or catalogValue.
- `sourceForm`: literal bool, literal number, quoted string, string path, Nix path literal, attrset container, list literal, expression, or absent optional value.
- `structuralRole`: leaf field row, list field, list node, child container reference, wrapper field value, derived read-only value, or catalog entry.
- `selectionPolicy`: closed enum, known reference catalog, suggestions only, raw text, raw expression, file picker, external action bound, or read only.
- `validation`: static syntax, schema type, catalog membership, static analysis, or evaluation derived.
- `ordering`: unordered attrset, ordered list, schema order field, DAG edges, or named template order.
- `provenance` and `state` for schema, catalog, and derived facts.
- `editability` and `commentAnchor`.

### 7.2 Rules

- A leaf panel is only for a leaf attrset container. A scalar, string, path string, bool, or number inside a panel is a FieldRow.
- A map or submodule value is a child container. It is not one leaf field.
- An ordered list is a list FieldRow for scalar elements or a list node with element/container children. It is not a singular leaf field.
- String path fields preserve string quoting and path text. They do not emit Nix path literals unless the source form is a Nix path literal.
- Path literals use file or directory pickers and relative path resolution. Dropping a file produces `./...` only in Nix path positions or when the user explicitly chooses path conversion.
- Closed sets use enum or catalog selections. Open sets use suggestions plus raw fallback. Read-only catalog values are viewed, not edited.
- Schema-derived typed controls appear only when schema version and context are known. Otherwise generic field rows or expression nodes appear.
- Dynamic values, open names, and unknown types never become closed search lists.

### 7.3 Examples

- `projectRootFile`: string path FieldRow with string-preserving file picker and raw fallback; resolved root preview is derived.
- `age.identityPaths`: ordered list of string paths, validating against Nix path literals, not a list of Nix path values.
- `home.packages` and `environment.systemPackages`: ordered package reference lists with catalog suggestions.
- `stateVersion`: typed version scalar FieldRow with optional release-catalog migration diagnostics.
- `hostPlatform` and `system`: open system string fields with catalog suggestions and raw fallback.
- `rev` and `narHash`: typed scalar validation fields. `ref`: string with optional remote or lock suggestions.
- `follows`: input path string with suggestions only from known inputs or lock graph, plus raw fallback.
- `restartUnits`, `reloadUnits`, `deployment.tags`, and `--on` tag globs: ordered lists or action fields with suggestions and raw fallback.
- `meta.description = { pre; post; }`: child container. `meta.maintainers`: list node with record container children.
- `sops.gnupg.qubes-split-gpg`: options container, not a leaf field.
- `install.modules`: open keyed map of host module classes, not fixed tabs.
- `disko.devices`: recursive schema containers with explicit ordering fields and content child containers.

## 8. Views and ownership

### 8.0 Application shell and per-file views

Repository-level sections are `Editor`, `Overview`, `Project`, and `Actions`, with a persistent Files sidebar listing `.nix` source files only. `flake.lock` is lock data, not a Nix source file, and never produces Nix parse diagnostics.

The per-file Editor has two views:

- `Canvas` is the primary visual editor. It renders structural and expression content on one spatial canvas: container panels, virtual containers, leaf panels, FieldRows, list structures, expression nodes, and typed links. Containers collapse and expand. Canvas interactions include selection, pan, zoom, fit, drag and drop, and inspector edit actions.
- `Raw text` is the canonical fallback editor. It applies syntax highlighting from rnix token spans and exposes explicit nixd diagnostics, completion, and hover actions with explicit states.

### 8.1 Structural view content

Rendered on the per-file Canvas. Shows source attrset containers, virtual containers, leaf panels, FieldRows, list structures, wrapper nodes, and expression field values for one file. Cross-file merged results are excluded.

### 8.2 Expression view content

Rendered on the per-file Canvas as expression nodes linked to field rows and containers. Shows expression graph nodes: literals, references, selections, function nodes, application nodes, operators, conditionals, assertions, list nodes, container references, imports, binding scope nodes, `with` open scope nodes, wrapper nodes, strictness annotations, and open or error nodes. CLI commands and file overview nodes are excluded.

### 8.3 File overview view

Repository-level section.

Nodes: source file, directory, root flake, nested flake, flake input, lock file and lock node, external input, channel, registry entry, store path, non-Nix data file, opaque secret reference, template, standalone entry point.

Edges: import, module inclusion, path data reference, flake input, flake follows, lock resolution, package source reference, semantic reference, unresolved or computed reference.

Excluded: flake outputs and re-exports, render previews, generated files and build artifacts, runtime bind mounts, install modules, host option paths, library catalogs, CLI commands, formatter or hook runs.

- Literal import relationships project to both an expression call node and a file overview import edge.
- Runtime search path entries belong to the inspector. File overview receives only actual external input, channel, or registry nodes.
- File overview source nodes have no comments. Comments belong in source files.
- Cycles are neutral.

### 8.4 Project semantic view

Repository-level section. Read-only derived view containing option paths, declarations, definitions, contributors, merge results, priorities, conflicts, cross-file references, flake outputs and checks, packages, per-system instances as instance tags on semantic nodes, transposition mappings, and evaluation-derived values with provenance and state.

Nodes link to contributing source anchors when known. Nodes without anchors are read-only. No comments. Editing routes through source-targeted actions.

### 8.5 Inspector, raw text, and action layer

- Inspector shows metadata, provenance, semantic state, evaluation previews, lock freshness, ordering metadata, runtime notes, and selected-node actions on the Canvas.
- Raw text is canonical and always available. It shows syntax highlighting from rnix token spans plus explicit nixd diagnostics, completion, and hover results with idle, loading, ready, unavailable, and error states.
- Action layer is a repository-level section containing external commands, builders, checks, updates, builds, deployments, formatter runs, and other tool operations.

## 9. Expression graph details

Node kinds: literal, reference, selection, function, application, operator, conditional, assertion, list, attrset container reference, import, binding scope, `with` open scope, wrapper, strictness annotation, open node, parse-error node.

Edge kinds: data dependency, scope binding, reference or selection, containment or membership, import or file link, merge contribution, fixed-point or recursive reference, and build or evaluation dependency where available.

Rules:

- Set-pattern function parameters and defaults are syntax. `builtins.functionArgs` mirrors names and default presence only. No types are invented.
- Curried definitions are nested function nodes. Application chains represent calls and partial application.
- Ellipsis is an open rest parameter. Suggestions from known call contexts are allowed; no closed accepted-extra list exists.
- Module argument recognition applies only in known module contexts; unknown module arguments can be open or partial.
- Callable markers appear on function nodes, builtin references or catalog entries, and callable attrset containers. `__functor` is a callable self-reference and call edge.
- Builtin call recognition and signatures come from static builtin metadata. Strictness of builtins and operators comes from syntax and builtin metadata first; evaluation gives derived value results only.
- Operators use syntax-known operand types first, optional evaluation hints second, and open state otherwise.
- `seq` and `deepSeq` are strictness annotations, not evaluation-order edges.
- Selection nodes have a base expression link, static and dynamic segments, and optional fallback. Dynamic segments have expression slots and no null omission.
- Attribute existence tests and attrpath pickers use suggestions only when the target set shape is known; open input and raw fallback are required otherwise.
- Pipes are operator nodes when the feature is enabled and open or parse-error nodes with raw fallback when disabled. Feature state is workspace policy.
- Invalid patterns, clauses, guards, or unsupported syntax produce open or parse-error nodes with raw source fallback.
- Interpolation coercion and implicit `__toString` invocations are derived metadata pointing to protocol attributes and source functions, not fabricated source call nodes.
- Source position results from `unsafeGetAttrPos` are optional derived data with provenance and state.

## 10. Module system model

### 10.1 Forms and arguments

- Module forms: source attrset container or set-pattern function expression node with attached container body.
- Module arguments are recognized as module-system arguments only in known module contexts.
- Function parameter rows come from syntax. Standard module arguments plus `specialArgs` and `_module.args` form module-argument scope, distinct from lexical `let`, `rec`, and lambda bindings.

### 10.2 Fields and helpers

- `imports`: module list rows plus file overview module inclusion edges.
- `options` and `config`: containers or expression values.
- `meta`, `_module`, `disabledModules`: explicit rows or inspector metadata.
- Direct top-level option path definitions remain source attrpath bindings.
- `lib.mkOption`, `lib.mkEnableOption`, and `lib.mkPackageOption` are call nodes with their actual arguments. Literal option declaration fields are source rows with schema hints, not schema metadata objects.
- `mkEnableOption` declares a boolean option. Companion `mkIf` links appear only when the source pattern is present or a semantic match is known.
- `optionals`, `optional`, `optionalAttrs`, `mkIf`, `mkMerge`, override, and ordering helpers are expression wrapper nodes preserving wrapped syntax.
- `optionalAttrs` gets a container child only for a literal attrset second argument.
- `submodule`: schema type for nested modules; accepts module values or module paths. `submoduleWith`: adds extra module arguments and `specialArgs`.
- `evalModules`: evaluation call node with optional derived results. `submoduleWith` is a type or schema constructor, not an evaluation entry.
- Compatibility helpers follow actual semantics:
  - `mkRenamedOptionModule`: old and new option path migration.
  - `mkRemovedOptionModule`: no destination path; removal explanation.
  - `mkAliasOptionModule` and `mkAliasDefinitions`: alias and definition forwarding, not generic path renames.
- Option declaration and definition paths are resolved in the project semantic view. Per-file panels show local source only.
- Merged values, priorities, conflicts, and cross-file contributors live only in the project semantic view.
- `imports` duplicate suppression is a semantic result.

## 11. Flake and lock model

- Literal top-level `flake.nix` attrset is a container. Computed flake expressions are expression nodes with optional schema hints.
- `nixConfig` is a source attrset with an editable anchor. Effective configuration rows and confirmation state are separate derived views.
- `outputs`: per-input pins appear only when both parameter shape and input table are known. `self` is a fixed-point reference.
- `inputs.self` is an implicit input or virtual prefix. Only `inputs.self.submodules` and `inputs.self.lfs` source attributes have individual editable anchors; resolved metadata is separate.
- Literal flake reference attrsets are containers or leaf panels. Computed references are expression nodes with parsed metadata.
- Reference type is a closed versioned enum. Parsed type detection is derived metadata.
- GitLab subgroups are encoded in `owner` and URL percent-encoding. There is no `subgroup` field.
- Revision fields use typed validation (`rev`, `narHash`); `ref` uses optional remote or lock suggestions; `dir` uses path field handling; `follows` uses known-graph suggestions plus raw fallback.
- Flake output tree is a project semantic view. Output validation is semantic, not a requirement for a syntactic derivation or lambda node. Per-system entries are instance tags on semantic nodes.
- Output nodes link to contributing source anchors when known, otherwise read-only.
- Lock files are optional. `flake.lock` parsing creates lock nodes and lock edges. `original` and `locked` fields belong to lock nodes; source input declarations link to them.
- Lock freshness is derived state. Update diffs are previews of explicit mutating actions.
- Source input cycles and lock cycles are neutral unless evaluation reports an error.
- Legacy flake output aliases require specific structural migration actions with preview, not generic renames.

## 12. Library schema model

### 12.1 Schema contract

A library schema declares:

- Identity, pinned input or source, version range, and catalog snapshot state.
- Field and option descriptors using the field model in section 7.
- Value shapes: scalar, list with element descriptor, attrset map with key policy, open keyed map, submodule, function-valued option with parameter descriptor, ordered spec, DAG, fixed-point reference, and derived result.
- Module classes, module argument sets, `specialArgs`, and `_module.args` contributions.
- Read-only catalog entries and library namespaces with search metadata and versioned provenance.
- Ordering rules: list order, DAG before and after edges, explicit order fields, partition identifiers, hook stages, and module priorities.
- Fixed-point or recursive reference declarations, such as cross-node references.
- Source link rules for external module references versus repository-indexed source files.
- Action contributions with targets, effect metadata, and confirmation requirements.
- Derived preview and result descriptors with evaluation or catalog requirements.
- Schema state handling: loading, ready, partial, stale, unavailable, or error; generic structural and expression fallback when schema is unavailable.

### 12.2 Schema rules

- Schemas enrich source syntax; they never create structural source containers without literal source syntax.
- Library namespaces, catalogs, option lists, and option functions are read-only catalog or library views until invoked in source or selected into a source field.
- Selecting a catalog entry inserts source syntax through a minimal splice.
- A library module from an external input is an external module reference unless its source file is indexed in the repository.
- A literal attrset value remains a container regardless of library schema. Schema fields are FieldRows only inside leaf containers.
- Schema-gated actions appear only when the pinned catalog marks them supported; otherwise show unavailable or migration state.
- Evaluation-derived library previews and results are derived values with provenance and state.

### 12.3 Library mappings

- flake-parts: flake option and output catalog read-only; `perSystem` function body is source container or expression; literal `perSystem.treefmt` or `perSystem.pre-commit` values are containers, computed values are expressions with schema hints; transposition is semantic mapping links; `withSystem` is a call node with system string argument; `getSystem` is a call node with derived config preview.
- flake-utils: library namespace and constants are read-only library values and suggestion sources; `defaultSystems` is resolved from flake input and follows; generated matrices are symbolic or evaluation-derived values; `flattenTree` has no rename fields.
- wrapper-modules: `lib`, `wrappers`, `wrapperModules`, and prebuilt catalog are read-only library views; `wlib.modules.*` are external module references or catalog entries; `install.modules` is an open host-class map; `buildCommand` and `overrides` are schema DAG nodes; extension calls are source call nodes; wrapper packages are derived values.
- home-manager: module forms follow the module system; activation entries are expression or DAG nodes; list-valued options use list fields or nodes; `home.sessionSearchVariables` is a distinct field.
- nix-darwin: module fields follow the module system; `system.defaults` uses structured domain and key fields; `launchd` uses structured unit entries; commands are actions; help commands are inspector actions.
- devenv: languages and services are catalog-backed schema panels; processes and tasks use DAG nodes; profiles are module containers; CLI commands and overrides are action builders; `devenv.yaml` and `devenv.lock` are devenv-specific external data files, not flake inputs or lock nodes.
- sops-nix and agenix: secret entries and templates are schema containers and fields; `.sops.yaml` and rules files are in-repo data files when present, or out-of-tree external tooling data; encrypted files are opaque references; runtime activation, recipient checks, and decryption are inspector or action-layer facts; secret outputs must never enter UI state.
- disko: recursive physical model uses schema containers and content child containers; partition order comes from explicit schema order fields, schema-defined order identifiers, or indices; block devices are host values with optional picker and raw fallback.
- impermanence: keyed persistence map is a container with path-keyed child containers or virtual containers; `users` and `parentDirectory` are child containers; runtime mounts and validation diagnostics are inspector or validation facts.
- treefmt-nix and pre-commit-hooks: formatter, hook, and language catalogs are read-only versioned metadata; source entries are containers with FieldRows; regex and command fields are raw or typed; generated configs are derived or action outputs; hook result fields `formatter`, `shellHook`, and `enabledPackages` are derived.
- colmena: hive and `nixosConfigurations` are flake output semantic nodes linked to source `makeHive` call nodes; node modules are module forms; cross-node `nodes` references are library-declared fixed-point edges; deployment tags use suggestions and raw glob fallback; CLI operations are actions.
- nixos-generators: legacy formats are versioned catalog entries with per-release support state; source format fields are editable; build variants are action-layer choices only when supported; `nixosGenerate` is an expression call node with migration diagnostic; `nixos-generate` is an external migration hint.

## 13. Ordering, fixed points, and cycles

- Attribute set order is not semantic. Source order is preserved for round-trip only.
- Lists are ordered and reorder through list actions.
- Schema order is explicit: DAG edges, order fields, partition identifiers, hook stages, module priorities, and named templates.
- Reorder actions require dependency validation, a preview, and source-anchored splices. Plain attrset reorder is not offered.
- Reference cycles are neutral and displayed as such.
- Known fixed-point constructs: `rec`, `let`, module `config` references, overlays `final: prev`, `self` in flakes, circular lock graphs where legal, and library-declared recursion such as Colmena cross-node references.
- Forced cyclic dependency errors are reported only when evaluation or static analysis establishes them.
- `__functor` is a callable self-reference and call edge, not a fixed point.
- Override chains are ordered semantic views over nested expressions. Reordering requires dependency validation and explicit source edits with preview.

## 14. Comments and documentation

### 14.1 Ownership and placement

Comment ownership follows section 5.2:

- Leading comment blocks attach directly above anchorable source nodes with no blank line.
- Blank-line-separated comments, section headers, orphan comments, and commented-out code remain unowned source trivia.
- Trailing same-line comments remain trailing trivia editable in raw source.
- Own-line comments inside lists and attribute sets attach to the nearest unambiguous source element or binding row, otherwise remain unowned.
- Comments never attach to virtual containers, list connections, leaf panels as objects, derived or semantic nodes, per-system instances, file overview nodes or edges, catalog entries, external nodes, or actions.

### 14.2 Forms and lifecycle

- New comments insert as consecutive `#` lines matching local indentation.
- Existing block comments remain raw editable trivia.
- Nested `/*` markers are legal text and the block closes at the first `*/`. The editor shows a descriptive hint only, with no escape insertion.
- Nix comments are never inserted inside strings or indented strings.
- Moving a source node moves its owned leading comment block.
- Deleting a node previews attached comments and offers delete or keep-as-orphan.
- Regenerating node source emits owned comments.
- Undo restores text and comments.
- Formatters run only through explicit actions with diff previews that preserve or remap trivia.

### 14.3 Documentation separation

- `mkOption.description`, `example`, `defaultText`, and `relatedPackages` are structured option metadata, not comments.
- `example` is an arbitrary Nix value rendered in Nix syntax; Markdown applies to documentation strings.
- External comment annotation conventions such as `@option` are opt-in decorations when a matching convention is loaded. They are not Nix syntax or automatic schema.
- Indented strings preserve exact source bytes. Dedent preview is read-only and no automatic reindent or retab occurs.

## 15. Action layer, runtime, and derived outputs

### 15.1 Action contract

Each Action declares:

- `actionId`, tool, label, and command builder.
- `targets`: source anchors, derived nodes, external nodes, files, or host contexts.
- `effectDomains`: none, repository source, lock file, Nix store, host configuration, network, secret material, external service, or build outputs.
- `mutating`: true when any effect domain is changed.
- `confirmation`: none, explicit, or strong confirmation for destructive, host, store-cleanup, or secret operations.
- `evaluationPolicy`: pure or impure, IFD allowed, network allowed, explicit opt-in.
- `outputPolicy`: stream, display once, capture non-secret derived result, produce artifact, or capture forbidden.
- `secretPolicy`: plaintext must never enter UI state, logs, previews, or persistent caches.
- `preview`: optional preview command or derived preview with availability conditions.
- `states`: idle, running, success, error, cancelled, blocked.

Rules:

- Actions are never expression nodes or file overview nodes.
- Source-mutating actions edit through source anchors and show a preview. They do not mutate derived objects directly.
- Derived nodes, catalog entries, and view decorations never execute actions by themselves.
- Actions that decrypt secrets cannot capture stdout or plaintext; decryption output is external to UI state.
- `nix flake update`, lock writes, formatter runs, container operations, deployments, and host switches require mutating status and appropriate confirmation.
- Evaluation actions such as `nix flake show` and `nix flake check` carry evaluation, network, IFD, and store effect metadata and can return derived results with states.
- Read-only informational commands are still actions, not source metadata.

### 15.2 Runtime and external notes

Inspector may show activation and generation behavior, mount mechanics, persistence requirements, host devices, environment values, tool limitations, authentication requirements, migration status, deprecation notes, and help links. These are runtime or external facts with provenance, not source warnings or semantic enrichment.

### 15.3 Derived outputs and previews

Generated files, build artifacts, package previews, derivation paths, resolved configs, image artifacts, formatted output, and plists are derived values with source, state, version key, and optional source links. They appear in inspector or project semantic views. They are not source truth or file overview edges. Preview selection is view-only and cannot change source except through an explicit source edit action.

## 16. Edit engine, persistence, and round-trip

- Views never modify bytes.
- Each edit is a minimal splice or deterministic splice set against source spans.
- Structural conversions, including flat attrpath to nested attrset, legacy let conversion, and legacy output alias migration, are explicit actions with preview and test.
- Preserve attribute order, attrpath style, quotes, indentation, parentheses, comments, and indented-string bytes.
- Reparse after each transaction and remap identity.
- Undo and redo operate on text transactions.
- No manual save. Edits persist atomically after debounce.
- Intermediate invalid syntax is allowed in memory and may be persisted; affected ranges use raw text and parse-error nodes.
- External edits are watched and reconciled. Conflicts enter explicit reload or merge states.
- Self-writes are ignored by watchers.
- Crash journal restores pending edits.
- Formatters never run implicitly; no format-on-save.
- Layout and view state live in a local user cache outside the repository. No editor metadata is written into Nix files.

## 17. Catalog authority and component corrections

### 17.1 Authority rules

- This V2 design is authoritative for representation.
- V2 annotations are the implementation-facing representation notes.
- V1 annotations are historical and non-authoritative. They are removed from active catalog parsing or clearly marked obsolete.
- Component item prose and V2 notes must not contradict. When item facts are wrong, both the item and its V2 note are corrected in the same change.
- Builtin, type, library, option, formatter, hook, and package catalogs are generated from or validated against pinned sources. Hardcoded nonexistent entries are not allowed.
- Catalog validation and annotation audit are required gates before implementation consumes component data.

### 17.2 Required component corrections

- Remove nonexistent `builtins.toTOML`.
- Remove invented `subgroup` flake reference field; subgroups live in `owner` and URL encoding.
- Remove duplicate `buildEnv` entry.
- Remove duplicate builtin entries including `tryEval`, `zipAttrsWith`, `storePath`, and `hashFile`.
- Correct `fetchTarball` (no `unpack` option), `fetchGit` argument schema, `tryEval` return shape, `functionArgs` scope, `seq` and `deepSeq` strictness semantics, `currentSystem` and `currentTime` impurity, `appendContext` map input, and `unsafeGetAttrPos` optional position data.
- Correct `outputOf` feature gate and `fromTOML` timestamp feature gate.
- Correct `types` catalog: remove or mark nonstandard entries, `addCheck` has no message parameter, `unique` is a merge constraint error, `shellPackage` is a type constraint, `coercion` previews are evaluation-derived.
- Correct `flattenTree` (no key rename fields), `eachDefaultSystem` (uses resolved `defaultSystems`, no editable suggestion field), `getBin` and `getOutput` (output path helpers, not executable path helpers), and `literalExpression` versus `literalMD`.
- Correct comments docs: nested block comment behavior, no escape syntax, no statement terminology, no format-on-save.
- Correct `mkOption`/`mkEnableOption`/`mkPackageOption` helper semantics, `submodule` versus `submoduleWith`, `evalModules`, alias helpers, and `optionalAttrs` literal child rule.
- Correct `nixConfig` as source plus derived configuration view, `.sops.yaml` and agenix rules file as in-repo data files when present, `nixos-generators` variant support states, and `disko` partition ordering rules.
- Correct stale visuals and item text that still conflict with V2 notes, including install target matrices, IFD badges, block comment errors, and attribute row reordering.

## 18. Open implementation details

The object model, projection rules, field dimensions, schema capabilities, action effects, anchor and comment eligibility, ordering and fixed-point rules, and catalog authority are fixed by this design. Remaining implementation details:

- Serialization format for library schema descriptors.
- Local cache location, invalidation, and eviction policy.
- Debounce timing, conflict UX wording, and crash journal format.
- Which catalogs are bundled and which are fetched from pinned inputs.
- Default background evaluation policy and user-facing permission prompts.
