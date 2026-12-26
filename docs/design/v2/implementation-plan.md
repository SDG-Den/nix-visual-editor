# Nix Visual Editor: V2 Implementation Plan

Status: draft implementation plan, updated so Part 1 is a self-hosted functional editor for its own flake and repository, using Rust with a GTK4 local UI.

Authority: `docs/design/v2/README.md` is the authoritative design. `DRAFT.md` and V1 documents are historical.

This plan was assembled from parallel workstream plans for Part 1, core engine, views and interaction, tooling/schemas/actions, and verification/governance/rollout.

## 1. Priority and milestone order

### Immediate goal

The program ships with its own flake and NixOS module. It must have all core functionality needed to work with the flake it comes in.

### Part 1

Part 1 is a self-hosted functional editor for its own program flake and the Nix source files that the flake uses. It is representative of the finished project: reduced in breadth, not in core functionality.

In scope for Part 1:

- Full lossless CST and static analysis over its supported surface.
- Full V2 object, anchor, identity, and projection model.
- Full edit engine with minimal splices, transactions, undo/redo, autosave, watcher and conflict handling, crash journal, and local layout cache.
- Full views needed to handle its repository: structural view, leaf panels and FieldRows, expression graph, file overview, project semantic view, inspector, raw text, action UI, comments, and field widgets.
- `nixd` integration where available, with fallback and explicit states.
- Lock parsing, lock graph, freshness, and explicit lock update preview/apply.
- Opt-in evaluation with policy, provenance, and state handling.
- Library schema runtime with the pinned catalogs and schemas needed for its own flake and repository files.
- Explicit action subset for self-hosting operations such as check, build, and lock update.
- Editing UI for its repository, including structured edits, raw expression/text fallback, comments, path drop, lists, and module option fields.

Reduced breadth for Part 1:

- Supported target files are the repository's own flake and Nix files used by that flake.
- The own flake remains a relatively simple program flake, not a large system flake.
- One target platform: `x86_64-linux`.
- One module ecosystem needed for its own module: NixOS module conventions.
- Schemas and catalogs cover the flake schema, nixpkgs `lib`, module types/functions, and package/build helpers used by the repository.
- Actions cover self-hosting operations required by the repository.
- Other V2 library adapters, system flakes, Home Manager, nix-darwin, devenv, and broad multi-ecosystem breadth come after Part 1.
- Unsupported constructs remain editable through raw expression or raw source fallback with diagnostics.

Part 1 is not a throwaway spike. Its crates, contracts, UI, persistence, semantic services, schema runtime, and CI become the foundation for later milestones.

### Full implementation

After Part 1, work broadens coverage to the full V2 language, view, catalog, library, action, and platform surface without replacing the Part 1 architecture.

## 2. Part 1: Self-hosted functional editor for its own flake

### 2.1 Scope decision

Part 1 must be fully capable of handling its own flake, including edits.

Core functionality is not reduced. Breadth is reduced.

Required core behavior:

- View operations remain byte-neutral.
- Edits are minimal source splices with round-trip stability.
- Undo/redo restores exact bytes and comment state.
- Autosave and watchers handle atomic writes, external edits, conflicts, and crash recovery.
- Object classes, anchors, projection links, and derived facts follow V2.
- Raw source view is always available and canonical.
- No implicit formatter. No implicit evaluation or nixd queries on keystrokes.
- Actions are explicit, effect-labeled, and never auto-run.

The own repository is the integration test. The editor must open itself, represent its files, edit them, use nixd/evaluation/schema metadata where available, and return valid, stable Nix source.

### 2.2 Repository layout

| Path | Role |
|------|------|
| `flake.nix`, `flake.lock` | Project flake, pinned `nixpkgs` input |
| `package.nix` | Package derivation for the editor |
| `nix/module.nix` | NixOS module |
| `nix/dev-shell.nix` | Development shell |
| `nix/checks/` | Flake checks |
| `crates/nve-*` | Rust core crates from section 4, starting with `nve-model`, `nve-syntax`, `nve-analysis`, `nve-anchors`, `nve-structure`, `nve-expr`, `nve-edit`, `nve-session`, `nve-persist`, `nve-layout`, `nve-testkit`, plus tooling/schema/action crates as needed |
| `crates/nve-cli` or app model mode | Headless model dump and intent runner for tests and demos |
| `crates/nve-ui/` | GTK4 local UI crate |
| `tests/fixtures/` | Nix fixtures and golden model snapshots |
| `docs/design/v2/stack-decision.md` | Stack decision record |

Build rules:

- Use `rustPlatform.buildRustPackage` from pinned nixpkgs.
- Commit `Cargo.lock`.
- Pin `rnix` through Cargo.
- Do not add flake-parts, flake-utils, Fenix, Crane, or Naersk to the project flake for Part 1.
- Keep core crates independent of GTK and other UI dependencies.
- Use deterministic JSON DTOs with byte offsets and source hashes for headless model output and fixtures; the GTK UI consumes Rust APIs directly.
- Package GTK4, libadwaita, and wrapper hooks in `package.nix`, not in the NixOS module.
- Package runtime dependencies in `package.nix`, not in the NixOS module.
- Target `x86_64-linux` for Part 1. Add other systems later.

### 2.3 Part 1 flake outputs

For `x86_64-linux`:

- `packages.x86_64-linux.default`
- `packages.x86_64-linux.nix-visual-editor`
- `apps.x86_64-linux.default`
- `devShells.x86_64-linux.default`
- `checks.x86_64-linux.*` with aggregate `checks.x86_64-linux.default`
- `nixosModules.default`

No formatter output is required for Part 1.

### 2.4 NixOS module

Use `programs.nix-visual-editor` under NixOS programs, not a service namespace. Part 1 installs a desktop application and starts no daemon.

Options:

- `programs.nix-visual-editor.enable`: boolean enable option.
- `programs.nix-visual-editor.package`: package option, default via `pkgs.callPackage ../package.nix { }`.

Behavior:

- When enabled, add `cfg.package` to `environment.systemPackages`.
- Default package through `package.nix`, not through flake `self`, to avoid recursive flake evaluation from `nixosModules.default`.
- No systemd unit, desktop configuration, or settings module in Part 1.

### 2.5 Own flake and supported repository surface

The project `flake.nix` remains a simple program flake:

- `description` string.
- `inputs.nixpkgs.url`.
- `outputs = { self, nixpkgs }: { ... }`.
- `packages.x86_64-linux.default` and `packages.x86_64-linux.nix-visual-editor`.
- `apps.x86_64-linux.default` using `type = "app"` and `program` via `lib.getExe`.
- `devShells.x86_64-linux.default`.
- `checks.x86_64-linux.*`.
- `nixosModules.default = import ./nix/module.nix`.

Part 1 supported repository files:

- `flake.nix`.
- `nix/module.nix`.
- `package.nix`.
- `nix/dev-shell.nix`.
- `nix/checks/*.nix`.
- `flake.lock` as lock graph data.

Part 1 must support the constructs actually present in these files:

- Literal attrsets, flat attrpaths, nested attrsets, virtual containers.
- Functions with set-pattern parameters, calls, selections, imports, references.
- Strings, paths, numbers, booleans, lists, comments.
- Module forms and module fields, `mkEnableOption`, `mkOption`, `mkIf`, `lib.types.*` used by the module, option declaration containers and config containers.
- Package/build helper calls and attribute sets used by `package.nix`, check files, and dev shell.
- File overview for imports and path references.
- Lock graph and freshness for `flake.lock`.

Constraints:

- The own `flake.nix` stays in a simple program-flake shape to keep its golden model readable.
- Helper files may use normal Nix constructs. Any construct not yet structurally represented remains editable through raw expression or raw source fallback with diagnostics.
- No `let`, `if`, `with`, `rec`, interpolation, dynamic keys, or operators are required in `flake.nix`; if used in helper files they must remain lossless and round-trip safe.
- Omit `nixConfig` unless needed for the project.

### 2.6 Part 1 core model and engine

Use rnix losslessly. Core functionality is full; breadth is limited to supported repository files.

Core model:

1. Parse files with exact bytes, hashes, parse errors, CST spans, trivia.
2. Literal attrset containers, virtual containers from attrpath prefixes, leaf detection including virtual children.
3. Leaf panels only for leaf containers; scalar, string, path, list, and expression values are FieldRows or expression slots.
4. Literal attrset arguments, branches, and bodies attach as containers to expression nodes.
5. Expressions used by the repository: functions, calls, selections, references, imports, lists, literals, module wrappers, and open or parse-error nodes with raw fallback.
6. Anchors, deterministic source identity, comment owners, projection links, duplicate suppression, and FieldDescriptor dimensions from V2.
7. File overview nodes and edges for source files, imports, path references, module inclusion, flake inputs, lock nodes, and unresolved computed references. No flake output nodes.
8. Project semantic view nodes for lock freshness and for option/output/package metadata from optional static, catalog, nixd, or evaluation sources.
9. Fact envelope with provenance, state, version key, contributors, and refresh policy.

Edit engine:

- Minimal text splices, transactions, previews, structured edits, raw edits, inverse transactions, undo/redo.
- Style preservation for attribute order, quote style, attrpath style, indentation, comments, indented strings, and parentheses.
- Row insert/delete/rename, list add/remove/reorder, comment edit, flat/nested conversion action, list/attrset edits, path replacement.
- Stable identity remap across reparse.
- Autosave with debounce, atomic writes, watcher, self-write suppression, external conflict states, group journal, crash recovery.
- Layout and view state in a local cache outside the repository.

Semantic and tooling:

- nixd adapter, lazy and cancellable, with explicit loading, ready, partial, stale, unavailable, and error states.
- Lock parser, lock graph, follows resolution, original/locked separation, freshness derived from local evidence.
- Pinned catalog subsets for builtins, nixpkgs lib/types, flake schema, and package/build helpers used by the repository.
- Schema runtime and compiler available; schemas for the own repository's flake and module fields; generic fallback when schema is missing or stale.
- Opt-in evaluation service for flake outputs, option metadata, and package metadata, with purity, IFD, network, and store policies.
- Minimal action layer for explicit self-hosting operations: lock update preview/apply, `nix flake check`, and package build. Each action declares effects, confirmation, states, and output policy.

Expected model assertions for the own flake:

- Root is a literal container with `description`, `inputs`, and `outputs`.
- `inputs` is a literal container. `nixpkgs.url` produces virtual `nixpkgs` container with one `url` FieldRow; `nixpkgs` is a leaf panel.
- `outputs` is a function node with `self` and `nixpkgs` parameters linked to a literal return container.
- Return bindings create virtual containers for `packages`, `apps`, `devShells`, `checks`, and `nixosModules`.
- `packages.x86_64-linux` is a leaf panel with expression rows `default` and `nix-visual-editor`.
- `apps.x86_64-linux` has direct literal child container `default`; `default` is a leaf panel with `type` and `program` rows.
- `devShells.x86_64-linux` and `checks.x86_64-linux` are leaf panels with call expression rows. Literal call arguments attach to the call node, not the virtual container.
- `nixosModules` is a virtual leaf container with a `default` row containing an import expression.
- `nixpkgs` and `self` selections stay expression nodes. No `legacyPackages` or `self.packages` container is synthesized.
- `nix/module.nix` is a function module with module arguments. Its `options` container includes declarations for `enable` and `package`; `mkOption` call arguments render as containers with schema hints for module types. Its `config` container includes a `lib.mkIf` wrapper around a list value.
- File overview contains flake root, source files, module import edge, and literal path references. It contains lock nodes and no flake output nodes.
- Lock graph includes root node, `nixpkgs` input, original and locked specs, and freshness state.

### 2.7 Part 1 UI, editing, and interaction

Views over one model:

- Structural view: literal and virtual containers, leaf panels, FieldRows, list nodes, wrappers, calls and functions owning attached containers. Editing of field values, row names, row insertion/deletion, list elements, comments, and paths.
- Expression view: function, call, selection, reference, import, list, literal, wrapper, and open or parse-error nodes. Supports slot editing for supported constructs and raw expression replacement with preview.
- File overview: source files, literal imports, module inclusion, path references, lock nodes. Filters and focus mode basic.
- Project semantic and inspector: lock freshness, module option metadata, flake output view from explicit evaluation, package metadata from pinned catalog or evaluation. Read-only, source-linked, with provenance and state.
- Raw text view: canonical source, parse-error regions, exact indented-string bytes, reveal from other views, full text edit through intents.
- Action UI: action cards for self-hosting actions with targets, effect domains, confirmation, preview, states, output policy.

Editing UI requirements:

- Field widgets driven by FieldDescriptor. Search-first for closed sets and known reference catalogs. Suggestions and raw fallback for open sets.
- Nix path widget versus string path widget. File drag/drop computes relative path from owning file directory and previews encoding.
- Scalar lists use list field rows; expression/container lists use list nodes and connections.
- Row and attr structures expose insert, delete, rename, flat/nested conversion with preview.
- Comments edit only eligible source objects; leading blocks move with nodes; block comment hint behavior; trailing trivia raw only.
- Unsupported syntax or unavailable structured operation routes to raw expression or raw text editing with parse diagnostics.
- No implicit edits during hover, selection, drag, pan, zoom, or search.
- Selection, focus, and collapse survive reparse through identity remap.
- Every pointer action has a keyboard equivalent.
- No secret content enters view state, cache, logs, or previews.

### 2.8 UI stack decision

The UI stack is decided: Rust core with `rnix` and a GTK4 local UI using `libadwaita`, matching the ojuny local UI convention. The application is a local desktop process with direct repository filesystem access. There is no browser frontend and no local HTTP server. The decision record is `docs/design/v2/stack-decision.md`.

P1-01 proves the stack against:

- Container and field-row rendering with many rows.
- Canvas or drawing-area navigation and drag-and-drop.
- Text input and raw fallback support.
- File drop and native file dialogs.
- Headless smoke-test feasibility under `xvfb-run`.
- NixOS packaging requirements with `wrapGAppsHook4`, GTK4, and libadwaita.
- One-language build simplicity.

Gate deliverable:

- Short decision record.
- Packaged GTK4 blank-window proof containing a canvas or drawing area, text input, and file-drop event log.
- Headless view-model or event-load feasibility note.
- Core model and view-model API independent of the GTK UI crate.

### 2.9 Part 1 checks

- `parserModel`: fixture and golden tests for lossless CST, containers, virtual containers, leaf transitions, FieldRows, lists, wrappers, expression nodes, comments, and parse errors.
- `ownFlakeModel`: exact model assertions for the repository's own `flake.nix`, `nix/module.nix`, `package.nix`, `nix/dev-shell.nix`, check files, and file overview.
- `viewOnlyByteNeutral`: model extraction and view-model load on temporary copy leaves file hashes unchanged and creates no repository files.
- `anchoredEdits`: scripted minimal edits on a temporary copy: description string, input attr edit, add/remove field, list add/remove, path replacement, module option description/default edit, comment add/edit; verify exact byte diffs, reparse, undo/redo exact bytes, and style preservation.
- `persistence`: debounced atomic autosave, self-write suppression, external edit conflict state, crash journal recovery, and no repository metadata.
- `identityAndProjection`: source identity, remap, link deduplication, cross-view projection identity.
- `schemaAndSemantics`: pinned catalog/schema subset, schema fallback states, nixd fake states and optional integration, evaluation policy states, lock graph and freshness.
- `lockUpdate`: lock update preview and apply on temporary copy; repository untouched until apply; stale preimage rejected.
- `nixosModuleEval`: evaluate NixOS configuration with module imported; enable adds package to `systemPackages`, disable does not.
- `uiSmoke`: GTK view-model and intent dispatch tests assert edit intents produce model changes through core and render states update; use `xvfb-run` where a display is needed.
- All checks run from `nix flake check`.

### 2.10 Part 1 acceptance and demo

1. Run `nix flake check` on `x86_64-linux`. All checks pass.
2. Run `nix build .#packages.x86_64-linux.default`.
3. Run `nix run .#apps.x86_64-linux.default -- .` from repository root.
4. Open own repository and verify structural, expression, file overview, inspector, raw text, lock graph, and module option views.
5. Perform real edits through the UI on a disposable worktree or copy:
   - edit `description`,
   - edit an input attribute,
   - add and remove a field,
   - edit a path argument via file drop,
   - edit a module option description and default,
   - add/remove a list element in `nix/module.nix` or a check file,
   - add and edit a comment,
   - undo and redo edits.
6. Verify each edit produces a minimal diff, autosaves, reparses, and passes `nix flake check` or the relevant build/check action after explicit confirmation.
7. Verify nixd completion/definition/option metadata appears where available, shows loading or unavailable states otherwise, and never queries per keystroke.
8. Verify explicit evaluation shows flake outputs, module options, or package metadata with provenance/state, and does not run automatically.
9. Verify schema panels for module fields use pinned catalog data and fall back to generic rows when missing or stale.
10. Verify lock freshness and update preview/apply on a temporary copy; no unconfirmed mutation.
11. Verify external edit conflict handling and crash recovery using fakes and workspace tests.
12. In a disposable `x86_64-linux` NixOS VM, import `nixosModules.default`, enable `programs.nix-visual-editor`, rebuild, and launch the installed GTK executable. Do not switch a host system.
13. Confirm no editor metadata is written to repository files and `git status` is clean after view-only operations.

### 2.11 Part 1 task list

| ID | Deliverable | Depends on | Done when |
|----|-------------|------------|-----------|
| P1-01 | UI stack decision record and GTK4 proof | none | `docs/design/v2/stack-decision.md` recorded; GTK4 proof with canvas or drawing area, text input, drop log; headless feasibility note |
| P1-02 | Flake, package, dev shell, checks scaffold; own simple flake | none | `nix build`, `nix develop`, `nix flake check` run; flake outputs in section 2.3 exist |
| P1-03 | NixOS module and module evaluation check | P1-02 | `programs.nix-visual-editor.enable` and `.package` work; eval check passes |
| P1-04 | Frozen core contracts and crate skeleton (CE-00, F0) | P1-02 | Model, anchor, field, link, edit, provider, persistence contracts compile and are documented |
| P1-05 | Lossless syntax, static analysis, anchors, identity (CE-01 to CE-04) | P1-04 | Parser/model/round-trip fixtures and identity keys pass; no panics on malformed input |
| P1-06 | Structural model, expression model, FieldRows, lists, wrappers, module forms (CE-05, CE-06) | P1-05 | Own-flake/module/package model assertions pass; leaf and virtual rules covered |
| P1-07 | File overview, lock parser/graph/freshness (CE-07, TSA-04, TSA-05) | P1-05 | Own file graph and lock freshness match fixtures; dynamic references unresolved |
| P1-08 | Edit core, structured edits, conversions, comments, path/list edits, identity remap (CE-10 to CE-13) | P1-05, P1-06 | Golden edit bytes, style preservation, comment rules, undo/redo, remap pass |
| P1-09 | Session pipeline, persistence, watcher, conflict, journal, layout cache (CE-14 to CE-18) | P1-08 | Autosave, crash recovery, conflict states, layout cache tests pass |
| P1-10 | Fact/state service, nixd adapter, minimal catalog/schema runtime, evaluation subset (TSA-01 to TSA-03, TSA-06/T07/T09/T10/T15/T16 subsets) | P1-04 | Own repository nixd/eval/schema fixtures and state fallback tests pass |
| P1-11 | Minimal action layer: lock update preview/apply, flake check, package build (TSA-17 to TSA-19, TSA-21 subsets) | P1-07, P1-10 | Actions show effects, confirmation, states; no auto-run; lock apply validated |
| P1-12 | Shared view primitives and field widgets (V-01, V-03) | P1-06, P1-08 | Descriptor resolution, search states, path/string-path, lists, file drop work |
| P1-13 | Structural, expression, raw text editing views (V-02, V-04, V-07) | P1-09, P1-12 | Own repo editable through views; byte-neutral viewing; parse-error fallback |
| P1-14 | File overview, project semantic, inspector, action UI (V-05, V-06, V-08) | P1-07, P1-10, P1-11, P1-12 | Own repo views and action states pass fixtures; no secret rendering |
| P1-15 | Interaction, drag/drop, keyboard/accessibility (V-09) | P1-12, P1-13 | Pointer operations have keyboard equivalents; drop previews pass |
| P1-16 | Fixtures, own-repo checks, headless intent tests, UI smoke (V-10, CE-19) | all prior | `nix flake check` includes parser, own model, edits, persistence, semantics, module eval |
| P1-17 | Self-hosted demo, VM install, acceptance record, fixes | P1-01 to P1-16 | Section 2.10 steps pass |

## 3. Full implementation architecture

The full plan uses these workstreams.

| ID | Workstream | Primary ownership |
|----|------------|-------------------|
| WS-A | Documentation and catalog governance | `docs/components/`, catalog manifests, generators, audit tooling |
| WS-B | Contracts, harness, test infrastructure | Shared contract crate, fixtures, fakes, invariant checkers |
| WS-C | CST, edit engine, persistence, watcher | Rust syntax/edit/persist crates, file I/O, journal |
| WS-D | Static analysis, anchors, identity, projections | Static analysis, identity, remap, link tables |
| WS-E | Structural and expression views, field widgets | View model crates and UI structural/expression surfaces |
| WS-F | File overview, project semantic view, inspector | Overview graph, semantic view, inspector |
| WS-G | Tooling, catalogs, schemas, evaluation | nixd adapter, lock parser, catalog pipeline, schema compiler/runtime, evaluation service |
| WS-H | Actions, runtime, secrets | Action registry, planner, runner, output/secret policy |
| WS-I | Comments, field descriptors, interaction | Comment ownership, field behavior, drag/drop, keyboard/accessibility |
| WS-J | Verification, integration, release hardening | Cross-cutting tests, fuzz, performance, release gates |

Part 1 implements the self-hosted representative slice across all workstreams: full core architecture and self-hosting functionality, reduced breadth in syntax, libraries, catalogs, actions, and platforms. After Part 1, the workstreams broaden coverage and hardening without replacing the Part 1 core.

## 4. Core engine plan

### 4.1 Core crate boundaries

| Crate | Responsibility |
|-------|----------------|
| `nve-model` | Immutable contracts: IDs, spans, anchors, object classes, FieldDescriptors, provenance, links/projections, provider drafts |
| `nve-syntax` | SourceText, line index, rnix facade, lossless CST, tokens, trivia, parse errors, comment scanner |
| `nve-analysis` | Scope, bindings, attrpath trees, literal classification, static builtin recognition, literal imports and paths, duplicates |
| `nve-anchors` | Anchor resolution, comment ownership, source identity keys, eligibility |
| `nve-structure` | Containers, virtual containers, leaf detection, FieldRows, list structures, wrappers, binding attachments |
| `nve-expr` | Expression graph nodes and relation drafts, selections, lambdas, applications, wrappers, strictness, open and parse-error nodes |
| `nve-index` | File graph, module graph, literal imports, paths, flake declarations, lock data, option declarations, enrichment slots |
| `nve-identity` | ObjectId allocation, remap, link matching, tombstones |
| `nve-projection` | Link table, duplicate suppression, view projection builders, read models |
| `nve-edit` | Splice validation, transactions, intent resolution, previews, inverse transactions, conversions |
| `nve-session` | Commit pipeline, snapshots, revisions, undo/redo state, external reconciliation, provider ingestion |
| `nve-persist` | Autosave, atomic writes, watcher, self-write suppression, crash journal, recovery |
| `nve-layout` | Local layout cache boundary and store |
| `nve-testkit` | Fixtures, assertions, simulation, property generators |

Boundary rules:

- Only `nve-syntax` references rnix.
- Views never mutate text or request writes.
- Only `nve-session` owns mutable engine state.
- No evaluation, nixd, network, or catalog refresh in the synchronous per-commit path.
- Only source-backed objects with writable anchors are editable.
- Only canonical source owners receive comments.
- Derived, catalog, external, link, and view objects are read-only.

### 4.2 Frozen contracts

Freeze before parallel derivation and view work:

- IDs: FileId, Revision, Generation, ObjectId, LinkId, TxId, ContentHash, VersionKey.
- SourceSnapshot, ParsedFile facade, ParseError, full byte coverage.
- AnchorSet variants: Span, Compound, Contributors, DerivedNone, ExternalNone.
- SpanAnchor, CompoundAnchor, ContributorAnchors, CommentAnchor, SourceIdentityKey, PathSegment, PersistedObjectKey.
- FactMeta, Provenance, FactState, DerivedIdentityKey, DerivedNode.
- Container, FieldRow, LeafPanel, FieldDescriptor enums, SchemaHint.
- Link, LinkDraft, LinkKey, EdgeRef, projection kinds and view scopes.
- EditIntent, EditTransaction, FileEdit, TextSplice, EditPlan, EditPreview.
- Engine trait snapshot, query, plan, commit, raw edit, undo, redo, provider ingestion.
- Persistence interfaces: backend, write request/receipt, journal record, watcher events.
- Layout key and local cache boundary.
- Fixture format and fake provider contracts.

Freeze gates:

- F0: workspace and model contracts.
- F1: rnix facade, static analysis API, identity rules.
- F2: structure/expression accessors, link draft producers, edit capability rules.
- F3: session, persistence, reconciliation, journal integration.

### 4.3 Core task list

| ID | Deliverable | Depends on |
|----|-------------|------------|
| CE-00 | Workspace skeleton, frozen model contracts, schema versioning | none |
| CE-01 | SourceText, line index, rnix lossless CST, parse errors, raw extraction | CE-00 |
| CE-02 | Comment scanner and CommentAnchor resolution | CE-01 |
| CE-03 | Static analysis: scopes, attrpaths, literal classification, builtins, literal imports/paths, duplicates | CE-01 |
| CE-04 | Anchor resolution, canonical comment ownership, identity keys, persisted keys | CE-02, CE-03 |
| CE-05 | Structural model: containers, virtual containers, leaf detection, FieldRows, lists, wrappers | CE-03, CE-04 |
| CE-06 | Expression graph nodes and relation drafts, open/error nodes | CE-03, CE-05 |
| CE-07 | Static project index: files, modules, flake declarations, lock data, options, references | CE-03 |
| CE-08 | Link table, duplicate suppression, projection builders for views | CE-05, CE-06, CE-07 |
| CE-09 | Derived registry, FactMeta handling, provider ingestion, contributor resolution | CE-00, CE-04 |
| CE-10 | Edit core: splice validation, transaction apply, previews, raw edits | CE-01, CE-02 |
| CE-11 | Structured edits: value, name, row insert/delete, comments, list edits | CE-04, CE-05, CE-10 |
| CE-12 | Explicit conversions and moves: flat/nested, node move with comments, list reorder | CE-11 |
| CE-13 | Identity registry and remap: keys, hints, fallback, tombstones, link remap | CE-04 |
| CE-14 | Session pipeline and immutable snapshots, commit, plan, query, provider ingestion | CE-08, CE-09, CE-11, CE-13 |
| CE-15 | Undo/redo history over text transactions | CE-10, CE-13, CE-14 |
| CE-16 | Autosave scheduler, atomic writer, watcher, self-write suppression, conflict states | CE-14 |
| CE-17 | Crash journal and recovery | CE-16, CE-10 |
| CE-18 | Layout cache boundary and local store | CE-00, CE-04 |
| CE-19 | Testkit, corpus, invariant assertions, property generators, fuzz targets | CE-00 |
| CE-20 | Integration hardening, performance, soak tests, documentation traceability | all |

Core acceptance highlights:

- Tokens and trivia reconstruct exact bytes for all inputs, including CRLF, Unicode, missing final newline, malformed input.
- No panic on arbitrary input.
- View operations produce zero writes and zero text changes.
- Edit transactions preserve untouched bytes exactly.
- Preview diffs match applied spans.
- Undo restores exact bytes and comments; redo restores post-edit bytes.
- Stable IDs survive unaffected edits; tombstoned IDs never reused.
- One semantic relationship yields one LinkId across views.
- Invalid intermediate syntax persists and recovers; structured edits inside error spans require raw edit.
- No evaluation, nixd, network, or catalog refresh in the synchronous commit path.
- Layout and all editor metadata never enter repository files.

## 5. Views and interaction plan

### 5.1 View contract rules

- Views import only read-only view model SDK and intent emitter. No edit engine or writer access.
- Views render immutable snapshots keyed by objectId and versionKey.
- One-way flow: gesture -> intent -> core validation/edit or action -> snapshot and remap -> re-render.
- Transient drafts exist only while a field editor is focused and are never auto-committed to a moved anchor.
- All non-syntax facts show provenance and state.
- Missing schema or catalog data falls back to generic rows and raw source.
- All pointer operations have keyboard equivalents.
- No secret material enters view state, cache, logs, previews, or inspector output.

### 5.2 View streams

| ID | Stream | Deliverable | Depends on |
|----|--------|-------------|------------|
| V-01 | Shared primitives | View shell, split panes, state badge, provenance popover, diagnostics marker, focus presenter | CE-00, CE-04 |
| V-02 | Structural view | Containers, virtual containers, leaf panels, FieldRows, list nodes/connections, wrappers | V-01, CE-05 |
| V-03 | Field widgets | Descriptor resolver, search selector, bool, number, string, path, string-path, list, read-only/derived widgets | V-01, CE-05, CE-11 |
| V-04 | Expression view | Expression node/edge renderers, scope panel, strictness, open and parse-error nodes | V-01, CE-06 |
| V-05 | File overview | Node/edge renderers, clustering, filters, focus mode, layout | V-01, CE-07 |
| V-06 | Project semantic view and inspector | Read-only semantic nodes, contributors, merge/priority, instance tags, inspector sections | V-01, CE-08, CE-09 |
| V-07 | Raw text adapter | Document-backed text editor, reveal, parse-error display, anchor selection sync, full source editing through intents, exact indented-string bytes | V-01, CE-01 |
| V-08 | Action layer UI | Action cards, targets, previews, confirmation, states, output policy, secret suppression | V-01, CE-14, action contracts |
| V-09 | Interaction and accessibility | Drag/drop controller, target preflight, keyboard command layer, accessibility tree alternative | V-01, V-02 registry, CE-04 |
| V-10 | View fixtures and mock providers | Deterministic fixtures for all views, states, parse errors, virtual containers, lists, instances | CE-19 |

Part 1 implements V-01 through V-10 for its supported repository surface. Later waves broaden view coverage to every V2 object and edge and add scale and accessibility hardening.

### 5.3 Field widget rules

- Resolution order: read-only/derived state, schema-gated typed control, policy control, value-kind control, raw fallback.
- No widget inspects library names or file names to choose behavior.
- Unknown descriptor combinations render generic raw field with warning.
- Choice provider returns choices with label, value, source, version, state, deprecation note. States: loading, ready, partial, stale, unavailable, error, no matches.
- Closed enums reject non-members. Suggestions never become closed validation.
- Raw fallback always available for open values.
- Nix path widget emits path literals. String path widget preserves quotes and string content.
- File drop computes path relative to owning source file directory; previews encoding; no silent path/string conversion.
- Scalar ordered lists use list FieldRows; expression or container lists use list nodes with connections.
- Read-only catalog and derived values have no edit controls; insertion is a separate action with target and preview.
- Drag never streams edits; drop emits one validated intent with preview where required.
- Every pointer action has keyboard alternative.

### 5.4 View acceptance highlights

- All view-only interactions leave file bytes unchanged.
- Structural view validates leaf and virtual rules; flat attrpath edits preserve flat style unless explicit conversion.
- Expression view shows no invented types; strictness and fixed-point distinctions correct; open/error syntax falls back to raw text.
- File overview excludes outputs, artifacts, runtime mounts, install modules, host option paths, and commands; cycles neutral; secret content never rendered.
- Project semantic view is read-only, source-linked, instance-tagged; edits route through actions with preview.
- Action UI never auto-runs; shows effect domains, confirmation, state, output policy; secret output never rendered.
- No repository layout metadata; cache outside repository.

## 6. Tooling, catalogs, schemas, and actions plan

### 6.1 Fact and cache model

- Every fact carries provenance, state, versionKey, refresh policy, contributors, coverage.
- States: loading, ready, partial, stale, unavailable, error. Stale and partial never promoted to ready.
- Version keys use canonical length-prefixed fields with schema tags, producer versions, pins, policies; timestamps never contribute.
- Memory cache for session, disk cache only for version-keyed non-secret static/catalog/schema data.
- Disk entries checksummed; corrupt entries unavailable, not partial.
- Invalidation is synchronous; late old-key results cannot satisfy new keys.
- No per-keystroke semantic queries; nixd and evaluation explicit or policy-approved.
- Lower authority cannot widen closed sets, create actions, or mark stale data fresh.

### 6.2 nixd integration

- Workspace-scoped lazy stdio JSON-RPC worker.
- Generated config in private cache, digest bound to pins and version.
- Sanitized environment, private home/cache, process group, clean shutdown.
- Capability probe advertises supported methods; unsupported becomes unavailable.
- Queries only for visible inspector, completion, or navigation targets.
- Completion idle coalescing; no keystroke requests.
- Cancellation through JSON-RPC and local tokens; late responses ignored.
- Config, pin, or lock changes fence old generation and restart.
- nixd output validated and treated as suggestions, not schema authority.

### 6.3 Lock parser and graph

- Parse flake.lock with raw bytes, JSON pointers, unknown fields, duplicate diagnostics, read-only.
- Supported lock versions; unsupported -> partial/unavailable, bytes preserved.
- Nodes, edges, original/locked specs, follows resolution, cycles neutral.
- Source declaration links by name and matching evidence, never position alone.
- Freshness: current, source-changed, unknown, incomplete with field-level evidence.
- No remote state or clock changes freshness.
- Update preview runs in isolated copy with declared network/store effects and preimage hashes.
- Apply is separate confirmed action with preimage check and lock-file write transaction.

### 6.4 Catalog pipeline

- Manifest pins Nix version, nixpkgs revision or library input rev, extractor version, snapshot digest, coverage, support gates.
- Deterministic offline extraction; no live network during normal editing.
- Immutable atomically published bundles; stale/incompatible bundles unavailable.
- Domains: builtins, types and nixpkgs lib, library schemas, formatters and hooks, languages and services, image variants.
- Validation rejects duplicates, removed entries, wrong signatures/feature gates, invalid descriptors and action metadata.
- Missing coverage falls back to generic rows and raw source with state.
- Part 1 includes pinned catalog subsets required for the own repository; later waves add all library catalogs.

### 6.5 Schema format and runtime

- Canonical versioned JSON document with declarations for fields, shapes, modules, contexts, catalogs, order specs, fixed points, source links, actions, derived results.
- Shapes: scalar, list, map open/closed, submodule, function, catalogValue, orderedSpec, dag, fixedPoint, derived.
- Compiler rejects duplicate IDs, unknown strict fields, dangling refs, selector widening, invalid order fields, missing action metadata, invalid cycles.
- Runtime resolution requires file identity, attrpath, known module class, system context, pin, and module arguments; missing context means no typed controls.
- Schema never creates source containers, never applies fields without literal leaf container, never picks ambiguous fragment by order.
- Open maps accept arbitrary keys; unknown values raw fallback; closed enums closed.
- Fixed points remain strongly connected components; legal cycles neutral.
- Source links distinguish indexed repo modules, external module references, data files, opaque secrets; computed paths unresolved.
- Schema-gated actions only when exact bundle ready and support flag true.
- Part 1 ships the schema runtime and schemas for the own flake, module system, nixpkgs lib/types, and repository package/build helpers. Other library adapters come after Part 1.

### 6.6 Evaluation service

- Disabled by default. Explicit action or opt-in background read-only policy.
- Typed request with flake identity, attr path, system, arguments, allowed effects.
- Policy fields: purity, IFD permission, network permission, store mode, environment.
- Pure evaluation does not mean no store writes.
- Policy preflight checks enforceability; unenforceable isolation returns blocked.
- Worker isolation: private home/cache/config, environment allowlist, process group, no secrets.
- Output bounded by bytes/depth/nodes/time. Cancellation kills group.
- Impure/secret-bearing results memory-only per policy.
- Evaluation cannot create source structure, authorize builds/deployments, or mark schemas current.

### 6.7 Action layer

- Action contributions declare tool, label, targets, effect domains, confirmation, evaluation policy, output policy, preview, concurrency.
- Effect domains: repository source, lock file, Nix store, host configuration, network, secret material, external service, build outputs, each with read/write/delete/execute mode.
- Mutating derived from changed domain. Confirmation levels: none, explicit, strong.
- Strong confirmation required for destructive, host switch, store cleanup, secret operations, irreversible external effects; never reused.
- Plans contain argv arrays, working dir, temp paths, env allowlist, effects, confirmation, preview, expiry keys. No shell string concatenation.
- Target resolution validates preimages, anchors, sources. Derived mutations require source anchors. Ambiguous/synthetic/missing anchors block.
- One mutating run per conflicting resource; read-only concurrent unless sharing target with mutation.
- Output policy: stream, display once, capture validated non-secret derived result, artifact link, or capture forbidden.
- Secret operations never capture stdout/stderr; external caller sink required. Secret values omitted from plans, previews, logs, caches.
- Previews are separate derived results; selecting preview never runs final action.
- Run states: idle, running, success, error, cancelled, blocked.
- Part 1 action subset: lock update preview/apply, flake check, package build. Full action catalog after Part 1.
- Quality gate uses sentinel secret through every sink.

### 6.8 Tooling task list

| ID | Deliverable | Depends on |
|----|-------------|------------|
| TSA-01 | Fact envelope, version keys, states, cache, subscriptions | none |
| TSA-02 | Query scheduler, invalidation, refresh, cancellation | TSA-01 |
| TSA-03 | nixd worker adapter, capability probe, restart, cancellation | TSA-01, TSA-02 |
| TSA-04 | Lock parser preserving bytes and unknown fields | TSA-01 |
| TSA-05 | Lock graph, follows resolution, freshness derivation | TSA-04, TSA-02 |
| TSA-06 | Catalog manifest, compatibility resolver, bundle store, validation | TSA-01 |
| TSA-07 | Builtins, types, nixpkgs lib extractors and indexes | TSA-06 |
| TSA-08 | Format, hook, language, service, image variant catalogs | TSA-06 |
| TSA-09 | Schema interchange format, validator, compiler | TSA-01 |
| TSA-10 | Schema runtime, context resolution, composition, fallback, links | TSA-02, TSA-09 |
| TSA-11 | flake-parts, flake-utils, wrapper-modules adapters | TSA-08, TSA-10 |
| TSA-12 | home-manager, nix-darwin, devenv, colmena adapters | TSA-08, TSA-10 |
| TSA-13 | sops-nix, agenix, disko, impermanence adapters | TSA-10 |
| TSA-14 | treefmt-nix, pre-commit-hooks, nixos-generators adapters | TSA-08, TSA-10 |
| TSA-15 | Process supervisor, cancellation, environment scrub, isolation probe | TSA-01 |
| TSA-16 | Evaluation service, policy validation, bounded typed results | TSA-02, TSA-15 |
| TSA-17 | Action schema, registry, effect/confirmation computation, plan builder | TSA-01, TSA-02 |
| TSA-18 | Target resolver, edit/lock preview integration, preimage checks | TSA-05, TSA-17 |
| TSA-19 | Action runner, output policies, secret sink enforcement, concurrency | TSA-15, TSA-17 |
| TSA-20 | Action controller, preview expiry, run journal, view-facing states | TSA-18, TSA-19 |
| TSA-21 | Lock update preview and apply action | TSA-05, TSA-18, TSA-19 |
| TSA-22 | Cross-component fixtures, failure matrix, property/spy tests | TSA-01 through TSA-21 |

Part 1 uses TSA-01, TSA-02, TSA-03, TSA-04, TSA-05, TSA-06 with pinned subsets, TSA-07 subset, TSA-09, TSA-10, TSA-15, TSA-16, TSA-17, TSA-18, TSA-19, TSA-21 subset, and TSA-22 fixtures for its surface. TSA-08, TSA-11 to TSA-14 and full domain breadth follow after Part 1.

## 7. Verification and governance plan

### 7.1 Authority order

1. `docs/design/v2/README.md`.
2. Corrected component item prose.
3. `> v2:` annotations in component docs, subordinate to design and corrected prose.
4. `DRAFT.md` and V1 design, historical only.
5. `> v1:` annotations, obsolete and never consumed.

Rules:

- V2 prose wins conflicts.
- Item prose and its V2 note must not contradict; fix both together.
- V1 annotations removed from active docs or archived. Active docs contain no v1 annotations.
- A V2 annotation contradicting corrected prose is a defect.
- Ambiguity opens a design decision; do not invent behavior in catalog files.

### 7.2 Catalog governance and component corrections

- Ledger of every component item and annotation with stable ID, file, heading path, item ordinal, normalized text hash, annotation version, status.
- Correction batches keyed by ledger IDs.
- Catalog manifests for builtins, types/lib, libraries, formatters/hooks, languages/services, image variants with pinned upstream, extractor version, digest, coverage, support gates.
- Generation deterministic and offline with pinned sources and hashes.
- No hardcoded nonexistent entries.
- Audit rules:
  - ANN-001 no active v1 annotations.
  - ANN-002 valid annotation grammar and attachment.
  - ANN-003 at most one V2 note per item.
  - ANN-004 required items have notes.
  - ANN-005 target item exists and is unique.
  - ANN-006 no orphan annotations.
  - ANN-007 text hash changes invalidate snapshots.
  - Contradiction fixtures reject legacy format-on-save, attribute reorder, closed open-set selectors, nonexistent fields, statement wording, block comment escape, comments on virtual/derived/overview objects, and stale visuals.
  - Descriptor invariants: no closed enum for open value, no editability without anchor, no commentAnchor on ineligible class, no schema-gated action without pinned support, no derived editability.
  - Action declarations include effectDomains, mutating, confirmation, evaluationPolicy, outputPolicy, secretPolicy, states; secret actions capture forbidden.
  - Pinned source resolution offline; regression fixtures for section 17.2 corrections.
- Required corrections from V2 section 17.2 are tracked as ledger items with regression fixtures.

### 7.3 Testing architecture

Test layers:

- Unit tests.
- Golden fixtures: `input.nix`, `expect.json`, optional `expect_bytes.nix`, `manifest.json`; snapshot updates require explicit review.
- Property tests: parse/render byte identity, minimal splices, identity remap, undo/redo, comment insertion exclusion, dynamic key handling, no closed selector for open values.
- Integration tests: edit engine, reparse, watcher harness, schema loaders, action runner fakes, provider states.
- End-to-end gesture subset on PR, full nightly.

Required scenario suites:

- Round-trip byte equivalence.
- View-only mutation free.
- Edit and undo exact bytes and identity.
- Invalid syntax recovery and persistence.
- External edit conflicts and watcher races.
- Comment movement, deletion, orphan, nested block hint, string exclusion.
- Indented string exact bytes and no auto reindent.
- Path drop relative path and string path versus Nix path.
- Search states loading/ready/partial/stale/unavailable/error and raw fallback.
- Projection identity across views and duplicate suppression.
- Schema fallback and no schema-created containers.
- Action confirmation matrix, effect domains, no view-triggered execution.
- Secret capture sentinel test through every sink.
- Persistence, crash journal, self-write suppression.
- Derived output read-only and provenance/state.

Fakes and determinism:

- Fake clock, temp workspace, fake watcher, fake nixd/catalog/evaluation providers, fake command runner.
- Secret sentinel values checked in every caught output, log, cache, preview, journal.
- Pinned locale, path abstraction, catalog versions.

### 7.4 CI gates

Order:

1. Format and lint.
2. Annotation and documentation audit.
3. Catalog manifest, descriptor invariants, duplicate checks, pinned source validation, regeneration diff.
4. Contract type checks and freeze check.
5. Unit tests.
6. Golden fixture tests.
7. Property tests with fixed seeds.
8. Integration tests.
9. End-to-end gesture subset.
10. Nightly: full E2E, randomized properties, sandboxed Nix evaluation, large-repo performance.

No network at test runtime. Catalog refresh is explicit maintenance producing reviewable diffs.

Quality bars:

- Zero failing annotation/catalog/truth checks.
- Zero byte round-trip failures.
- No flakes tolerated or retry-to-pass.
- New behavior requires fixture or property.
- Bug fix requires regression test.
- No raw Nix source string construction in feature code; all generation through tested splice helpers.
- UI code never imports catalog/evaluation providers directly.
- No evaluation/network triggered by keystroke analysis.
- Secret sentinel scan zero.

### 7.5 Governance workstreams and waves

| ID | Workstream | Ownership |
|----|------------|-----------|
| WS-A | Docs correction and catalog governance | docs/components, manifests, generators, audit tooling |
| WS-B | Contracts, harness, test infrastructure | shared contract crate, fixtures, fakes |
| WS-C | CST, edit engine, persistence, watcher | syntax/edit/persist crates |
| WS-D | Static analysis, anchors, identity, projections | analysis/anchors/identity/link crates |
| WS-E | Structural/expression views, field widgets | view crates and UI surfaces |
| WS-F | File overview, semantic view, inspector | overview/semantic/inspector |
| WS-G | Library schemas, catalogs, evaluation, nixd | tooling/schema crates |
| WS-H | Action layer, runtime, secrets | action runner and policies |
| WS-I | Comments, field descriptor behavior, interaction | comment/field/interaction |
| WS-J | Verification, integration, release hardening | tests, fuzz, performance, release gates |

Part 1 is a vertical slice across these workstreams for the own repository. Broadening waves after Part 1:

| Wave | Parallel work | Exit condition |
|------|---------------|----------------|
| W0 | Complete WS-A ledger and full component corrections; WS-B finalize contracts/harness; WS-J full verification fixtures | All active v1 removed, correction ledger closed, contracts and harness frozen, catalog audit active |
| W1 | Full syntax and static breadth: all V2 expression and structural constructs, comments, descriptors, full file overview topology | Complete language coverage fixtures, full comment/descriptor suites pass |
| W2 | Full schema and catalog breadth: all catalog domains, all V2 library adapters, schema composition, nixd/pin refresh, evaluation policy breadth | All library mapping and schema fallback fixtures pass |
| W3 | Full action and runtime breadth: complete action library, effect/confirmation/output policies, host/deploy/build/store actions, secret safeguards | Action matrix, secret sentinel, derived preview suites pass |
| W4 | Full view and interaction breadth: all semantic views, accessibility, scale, layout, search states, large graph performance | View and accessibility suites pass on large fixtures |
| W5 | Full release hardening: multi-system support, soak/crash recovery, performance budgets, schema refresh workflow, cleanup, all CI gates | Daily-use candidate accepted; cleanup complete; risks closed |

Part 1 already includes the core slices of W0 through W4 for its own surface. W0 catalog governance for the Part 1 surface may run in parallel with Part 1; product breadth expands only after P1 acceptance.

### 7.6 Sub-agent execution rules

Ownership:

- One primary owner per directory tree. No two agents edit same file in a wave.
- Shared contract files have a contract owner. Other agents propose changes.
- Test fixtures belong to the behavior workstream; shared harness belongs to WS-B; cross-workstream integration fixtures belong to WS-J.
- `docs/components/` edited only by WS-A. Other workstreams file ledger items.
- Generated catalog output written only by generator; no hand edits.
- Contract changes batched at wave boundaries; no silent type expansion.

Handoff format:

- Workstream and wave.
- Task IDs and ledger IDs.
- Files added/modified/deleted with ownership confirmation.
- Contracts consumed and version; contract changes with approved reference.
- Tests added/updated by suite and fixture name.
- Commands run and results, including audit and fixture diff.
- Known gaps, breadth items for later milestones, follow-up ledger IDs.
- Risks or design decisions needed with V2 section reference.
- Cleanup notes.

Handoff acceptance:

- Reviewer applies patch in clean worktree, runs gates, confirms ownership.
- Behavior changes without tests rejected unless docs-only with audit output.
- Frozen contract changes without approval rejected.
- Snapshot changes require explicit summary.

Integration checkpoint:

1. Freeze contract changes.
2. Clean integration worktree at wave branch.
3. Apply patches in dependency order: contracts, harness, core, providers, views, actions.
4. Run full offline gates and wave integration suite.
5. Run cross-view projection and byte-neutrality checks.
6. Inspect generated catalog and doc ledger deltas.
7. Record issues as owned tasks; no in-wave hotfixes to frozen contracts without fast-track note.
8. Tag wave checkpoint on green; record breadth items for later milestones.

## 8. Milestones

| Milestone | Contents | Acceptance |
|-----------|----------|------------|
| P1 | Self-hosted functional editor for its own program flake and Nix source files, with editing, nixd, lock, opt-in evaluation, minimal schemas, actions, persistence | Section 2.10 acceptance steps pass; representative core functionality, reduced breadth |
| M0 | Full governance and catalog foundation | Ledger closed for all component files; no active v1 annotations; manifests and audit CLI; frozen contracts and harness |
| M1 | Full language and representation breadth | All V2 syntax, expression, structural, comment, field, and file overview behaviors covered by fixtures |
| M2 | Full semantic, tooling, and schema breadth | All catalog domains, all V2 library adapters, nixd/evaluation policy breadth, schema composition and refresh |
| M3 | Full action and runtime breadth | Complete action library, effect/confirmation/output/secret policies, host/deploy/build/store actions, derived outputs |
| M4 | Full view and interaction breadth | All views, accessibility, scale, search states, drag/drop breadth, large graph performance |
| M5 | Daily-use release candidate | Multi-system support, soak and crash recovery, performance budgets, complete cleanup, all CI gates green |

## 9. Cross-cutting risks and controls

| Risk | Control |
|------|---------|
| Component docs contradict V2 | Ledger closure, contradiction fixtures, WS-A ownership, audit gate |
| Catalog drift from pins | Manifests, deterministic offline generation, regeneration diff, regression fixtures |
| Byte round-trip regression | Lossless CST tests, property tests, no raw string source construction, golden diffs |
| Identity breaks after reparse | Structural key first, explicit hints, span fallback only for ambiguous nodes, tombstone IDs, projection tests |
| Comment loss or misplacement | Canonical owner per source slot, eligibility predicates, negative fixtures, move/delete/orphan tests |
| Virtual container edits rewrite flat syntax | Style-preserving splice tests, explicit conversion action |
| External watcher races or overwrites | Atomic writes, base hashes, self-write ledger, serialized event queue, conflict states |
| Schema overreach invents structure | Schema only enriches, never creates containers; generic fallback; stale schema ignored |
| Library breadth expands scope | Part 1 interface supports schema runtime; adapters added by wave with pinned fixtures |
| Secret leakage | Capture forbidden policy, external sinks, sentinel tests across all sinks, secret-free caches |
| Actions mutate without confirmation | Effect domains, strong confirmation for destructive hosts/stores/secrets, preview required |
| Parallel agent collisions | Directory ownership, contract owners, freeze checks, wave gates, clean integration worktrees |
| Parse limitations | rnix facade isolation, raw fallback, fuzz/corpus, error-span edit refusal |
| Evaluation/network side effects | Disabled by default, explicit policy, preflight isolation checks, no keystroke evaluation |
| Test flakiness | Fake clock/watcher/fs, no retry-to-pass, quarantine with owner |
| Part 1 scope expands or narrows core | Part 1 breadth contract in section 1; core functionality full; later milestones expand breadth, never replace architecture |

## 10. Cleanup and release gates

- Remove active V1 annotations from component docs. Archive only if traceability is needed.
- Resolve every component ledger item; no open items at M5.
- Remove temporary dual-read paths and feature flags before M5.
- Remove stale visuals that contradict V2.
- Consolidate duplicate helpers for spans, comments, descriptors, and catalog lookup.
- Ensure generated catalogs are reproducible with no manual edits.
- Replace quarantined tests; no permanently skipped suites.
- Remove debug paths that could emit source content or secrets.
- Refresh documentation for local cache, catalog refresh, and fallback behavior.
- At M5 run repository-wide audit for legacy terms, v1 annotations, duplicate IDs, unreferenced fixtures, dead flags, and unowned docs claims.
