# Nix Visual Editor: Part 1 Build Plan

Status: active implementation plan.

Authority: `docs/design/v2/README.md`, `docs/design/v2/stack-decision.md`, and `docs/design/v2/implementation-plan.md`.

## Goal

Ship a working Part 1 self-hosted functional editor for the repository's own program flake and Nix source files. The application is a Rust core with `rnix` and a GTK4 local UI using `libadwaita`. There is no browser frontend and no local HTTP server.

## Crate layout

| Crate | Responsibility |
|-------|----------------|
| `nve-model` | Shared DTOs, IDs, spans, object classes, anchors, field descriptors, provenance and state, overview, lock, provider and action types |
| `nve-syntax` | Source text, line index, rnix lossless CST, parse diagnostics, comments, scopes, structural and expression model, links |
| `nve-edit` | Edit transactions, minimal splices, undo and redo, workspace, autosave, journal, watcher, conflict state, layout cache |
| `nve-tooling` | File overview, lock parser and graph, schema runtime and pinned catalog subset, nixd adapter, evaluation service, action layer |
| `nve-ui` | GTK4 and libadwaita application: file browser, structural, expression, file overview, project semantic, lock, raw text, inspector, actions, drag and drop, field widgets |
| `nve-cli` | Headless model, overview, lock, edit, action, and acceptance commands for tests |

## Build rules

- Use `rustPlatform.buildRustPackage` with `cargoLock.lockFile`.
- Pin `rnix` 0.11 and `rowan` 0.15 through Cargo.
- Pin GTK and libadwaita through Cargo using `gtk4` 0.9 with `v4_10` and `libadwaita` 0.7, matching ojuny local UI tools.
- Package GTK4, libadwaita, and `wrapGAppsHook4` in `package.nix`.
- Keep core crates independent of GTK and other UI dependencies.
- Target `x86_64-linux` for Part 1.
- Do not add flake-parts, flake-utils, Fenix, Crane, or Naersk to the project flake for Part 1.
- Use deterministic JSON DTOs with byte offsets and source hashes for headless model output and fixtures; the GTK UI consumes Rust APIs directly.

## Flake outputs

For `x86_64-linux`:

- `packages.x86_64-linux.default`
- `packages.x86_64-linux.nix-visual-editor`
- `apps.x86_64-linux.default`
- `devShells.x86_64-linux.default`
- `checks.x86_64-linux.*` with aggregate `checks.x86_64-linux.default`
- `nixosModules.default`

## NixOS module

- `programs.nix-visual-editor.enable`: boolean enable option.
- `programs.nix-visual-editor.package`: package option, default through `pkgs.callPackage ../package.nix { }`.
- When enabled, add `cfg.package` to `environment.systemPackages`.
- No daemon, systemd unit, desktop configuration, or settings module in Part 1.

## Work packages

| ID | Work | Owner | Paths |
|----|------|-------|-------|
| BB-01 | Workspace, flake, package, module, dev shell, check scaffold | orchestrator | `flake.nix`, `package.nix`, `nix/`, `Cargo.toml` |
| BB-02 | `nve-model` shared contracts | orchestrator | `crates/nve-model/` |
| BB-03 | `nve-syntax` parser, structural and expression model, scopes, comments, field descriptors | subagent | `crates/nve-syntax/` |
| BB-04 | `nve-edit` edit engine, undo and redo, autosave, journal, watcher, layout cache | subagent | `crates/nve-edit/` |
| BB-05 | `nve-tooling` file overview, lock parser and graph, schema runtime, nixd adapter, evaluation service, action layer | subagent | `crates/nve-tooling/` |
| BB-06 | `nve-ui` GTK4 and libadwaita application | subagent | `crates/nve-ui/` |
| BB-07 | `nve-cli`, tests, fixtures, Nix checks, acceptance evidence | subagent | `crates/nve-cli/`, `nix/checks/`, `tests/` |

Ownership rules:

- One owner per crate directory. Sub-agents do not edit another work package's crate without orchestrator approval.
- The orchestrator owns `Cargo.toml`, `Cargo.lock`, `flake.nix`, `package.nix`, `nix/`, and shared plan files.
- Sub-agents report compile commands, test results, and any needed core API changes back to the orchestrator.
- No sub-agent writes a browser frontend, HTTP server, or web UI.

## Functional scope for Part 1

Core model and syntax:

- Lossless source text and exact bytes, content hashes, line index, parse errors, trivia.
- Literal attrset containers, virtual containers from attrpath prefixes, leaf detection including virtual children.
- Expression nodes for literals, references, selections, functions, calls, imports, lists, wrappers, open and parse-error nodes.
- FieldRows with value kind, source form, structural role, selection policy, editability, comment anchor, and value text.
- Comments as leading trivia with ownership and comment anchors; trailing comments are not owned.
- Scopes with lambda parameters, let bindings, rec bindings, with scopes, module arguments, and flake inputs.
- Field descriptors and search choices from schema and context: closed enums, suggested open values, raw fallback, read-only derived values.
- Projection links and duplicate suppression for cross-view identity.
- File overview nodes and edges for source files, imports, module inclusion, path references, flake inputs, lock file, lock nodes, and unresolved references. No flake output nodes.
- Lock parser preserving bytes and unknown fields, lock nodes and edges, original and locked specs, follows resolution, and freshness. Freshness states are current, source-changed, unknown, and incomplete. No remote clock state.

Edit engine and persistence:

- Minimal text splices for field value edit, raw edit, field add, delete, rename, list add, remove, reorder, comment add/edit, path replacement, and flat/nested conversion.
- Attribute order, attrpath style, quote style, indentation, parentheses, comments, and indented-string bytes preserved.
- Undo and redo over text transactions with exact byte restoration.
- Autosave with debounce, atomic writes, self-write suppression, external edit conflict states, crash journal recovery, and local layout cache outside the repository.
- Stable identity remap across reparse.

Tooling:

- File overview from syntax and literal paths.
- Lock graph and freshness from `flake.lock` and source input declarations.
- Schema runtime with pinned catalog subset for builtins, nixpkgs lib and types, flake fields, module fields, and package and build helpers used by this repository.
- nixd adapter with lazy stdio JSON-RPC, capability probe, cancellable queries, and states loading, ready, partial, stale, unavailable, error.
- Opt-in evaluation service with purity, IFD, network, and store policies and bounded output.
- Action layer for lock update preview and apply, `nix flake check`, and package build. Each action declares effect domains, confirmation, states, and output policy. No action runs automatically.

GTK UI:

- File browser with file drag into field targets producing relative paths.
- Structural view with literal and virtual containers, leaf panels, FieldRows, lists, wrappers, calls, and functions.
- Expression view with expression nodes and scope display.
- File overview view with nodes, edges, filters, and focus.
- Project semantic and inspector view with lock freshness, module option metadata, flake output state, and provenance.
- Raw text view with parse-error display and full source editing.
- Action UI with effect, confirmation, preview, state, and output policy display.
- Field widgets driven by descriptors: search-first selectors for closed sets and known catalogs, suggestions plus raw fallback for open sets, boolean, number, string, string path, Nix path, list, and read-only derived widgets.
- Comment editing only on eligible source objects.
- Every pointer action has a keyboard alternative.

## Verification and acceptance

Run from the repository root:

- `nix develop .# -c cargo test --workspace`
- `nix flake check`
- `nix build .#packages.x86_64-linux.default`
- `nve-cli model flake.nix`
- `nve-cli overview`
- `nve-cli lock`
- `xvfb-run -a nix run .# -- .` for the GUI smoke demo where display support is available.

Required checks:

- `parserModel`: lossless bytes, containers, virtual containers, leaf transitions, FieldRows, lists, wrappers, expression nodes, comments, parse errors.
- `ownFlakeModel`: model assertions for own `flake.nix`, `nix/module.nix`, `package.nix`, `nix/dev-shell.nix`, check files, and file overview.
- `viewOnlyByteNeutral`: model extraction and view-model load on a temporary copy leave file hashes unchanged and create no repository files.
- `anchoredEdits`: minimal edits on a temporary copy for description, input attribute, field add and remove, list add and remove, path replacement, module option description and default, comment add and edit; exact byte diffs, reparse, undo and redo, style preservation.
- `persistence`: debounced atomic autosave, self-write suppression, external edit conflict state, crash journal recovery, no repository metadata.
- `identityAndProjection`: source identity, remap, link deduplication, cross-view projection identity.
- `schemaAndSemantics`: pinned catalog and schema subset, schema fallback states, nixd fake states, evaluation policy states, lock graph and freshness.
- `lockUpdate`: lock update preview and apply on a temporary copy; repository untouched until apply; stale preimage rejected.
- `nixosModuleEval`: evaluate NixOS configuration with the module imported; enable adds package to `systemPackages`, disable does not.
- `uiSmoke`: GTK view-model and intent dispatch tests prove edits flow through core; display-dependent tests run under `xvfb-run` where needed.
- `vmInstall`: disposable `x86_64-linux` NixOS VM imports the module, enables the program, verifies the installed executable, and runs `nix-visual-editor --smoke` under Xvfb.

## Completion

Part 1 is complete when the checks pass, the package builds, the GTK application opens the repository and edits it on a temporary copy, and the acceptance record lists every Part 1 requirement with its evidence.
