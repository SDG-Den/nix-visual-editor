# Nix Visual Editor: Part 1 Acceptance

Status: implemented and verified.

Authority: `docs/design/v2/README.md`, `docs/design/v2/stack-decision.md`, `docs/design/v2/implementation-plan.md`, `docs/design/v2/part1-build-plan.md`, and `docs/design/v2/visual-editor-plan.md`.

## Result

Part 1 is a self-hosted functional editor for this repository's own program flake and Nix source files. The application is a Rust core with `rnix` and a GTK4/local UI using `libadwaita`. It has no browser frontend, no HTTP server, and no daemon.

The repository contains:

- `flake.nix`, `flake.lock`, `package.nix`, `nix/module.nix`, `nix/dev-shell.nix`
- `nix/checks/` for package, catalog, own-model, NixOS module evaluation, GTK UI smoke, and disposable NixOS VM install checks
- `crates/nve-model`, `nve-syntax`, `nve-edit`, `nve-tooling`, `nve-ui`, `nve-cli`
- `catalogs/part1.json` pinned to the repository's nixpkgs revision and current Nix

## Verification evidence

Run from the repository root:

| Command | Result |
|---------|--------|
| `nix develop .# -c cargo fmt --all -- --check` | clean |
| `nix develop .# -c env XDG_RUNTIME_DIR=/run/user/1000 xvfb-run -a cargo test --workspace --locked` | 103 tests passed, 0 failed |
| `nix flake check --cores 1` | all checks passed: `package`, `catalog`, `model`, `moduleEval`, `uiSmoke`, `vmInstall`, and `default` |
| `nix build .#packages.x86_64-linux.default --no-link` | package builds and installs `nix-visual-editor` and `nve-cli` |
| `nix develop .# -c xvfb-run -a nix run .# -- --smoke .` | GTK window opens on the repository and exits 0 |

The `model` check runs `nve-cli model` over `flake.nix`, `nix/module.nix`, `package.nix`, and `nix/dev-shell.nix`, then runs `nve-cli overview` and `nve-cli lock` and asserts the own-repository contract.

The `catalog` check validates every `lib_types` and builtins entry against pinned nixpkgs and Nix.

The `vmInstall` check boots a disposable `x86_64-linux` NixOS VM, imports `nixosModules.default`, enables `programs.nix-visual-editor`, verifies the installed executable, and runs `nix-visual-editor --smoke` under Xvfb. No host system is switched.

## Part 1 requirements

| Requirement | Status | Evidence |
|-------------|--------|----------|
| Open a git repository or flake directly and edit real Nix files in place | implemented | `nve-edit` Workspace, `nve-ui` Files sidebar and Canvas, edit CLI tests |
| Visual editor canvas is the primary per-file surface | implemented | spatial node and edge Canvas with containers, leaf panels, expression nodes, collapse/expand, zoom, pan, drag/drop, and inspector actions |
| Repository-level views are separated from per-file views | implemented | top-level Editor, Overview, Project, Actions; per-file Canvas and Raw text |
| `flake.lock` is lock data, not a Nix source file | implemented | `.nix` filtering, core non-.nix model guard, Project lock routing, regression tests |
| No separate document format and no manual save | implemented | Workspace persistence with debounce/atomic writes; UI autosave timer |
| Round-trip stability and minimal splices | implemented | lossless syntax tests, anchored edit tests, exact byte undo/redo tests |
| Preserve comments, formatting, attrpath style, quotes, indented strings, parentheses | implemented | syntax, edit, and workspace tests; source spans used for every splice |
| Drag-and-drop, file drag creating relative paths, drop preview | implemented | GTK drag sources and drop targets, `nve-ui/src/util.rs` drop tests, confirmation dialog |
| Modular architecture | implemented | separate model, syntax, edit, tooling, UI, and CLI crates |
| Show available inputs, bindings, module arguments, and references | implemented | scopes and bindings in syntax model; Canvas and inspector bindings sections |
| Search-first fields where choices are known | implemented | schema descriptors/catalogs, descriptor-aware dialogs, field widget tests |
| Canvas with containers, leaf panels, FieldRows, lists, wrappers, calls, functions | implemented | syntax model tests, GTK Canvas graph and layout tests, UI smoke |
| Expression graph on Canvas | implemented | expression nodes and links in `canvas_model`, view filter and selection tests |
| File overview | implemented | overview graph tests, cairo diagram and node/edge list, `.nix` and lock click routing |
| Project semantic and inspector views | implemented | lock freshness, module/flake field metadata, provenance/state, evaluation results |
| Raw text view with syntax highlighting and nixd LSP | implemented | rnix highlight ranges, nixd diagnostics, completion, hover, explicit states, raw view tests |
| Parse-error fallback | implemented | raw editor view, parse diagnostics, edit engine tests |
| Comments | implemented | comment ownership scanner, comment lifecycle tests, comment dialog |
| Lists and list reorder | implemented | syntax list nodes, list edit and reorder tests, Canvas list nodes and inspector controls |
| Flat/nested conversion | implemented | edit conversion tests and Nest/Flatten actions |
| Undo and redo | implemented | Workspace history tests, UI Undo/Redo buttons |
| Autosave, watcher, external conflicts, crash journal, layout cache | implemented | Workspace persistence tests and UI timers; cache and journal live outside repository |
| Lock graph and freshness | implemented | lock parser tests, own lock freshness check, project view |
| nixd integration | implemented with fallback | lazy stdio LSP client in `nve-tooling`: probe, diagnostics, completion, hover; explicit Raw text and Canvas queries; unavailable/error states when nixd is absent |
| Evaluation service | implemented, opt-in | policy-checked `nix eval`/`nix flake show` service with bounded output, explicit UI action |
| Schema runtime and pinned catalog subset | implemented | `SchemaRuntime`, `catalogs/part1.json`, catalog validation check, descriptor tests |
| Action layer | implemented | action specs for lock preview/apply, flake check, package build, and flake outputs; confirmation, effects, previews, and states in tooling and GTK UI |
| Own simple program flake and repository files | implemented | own-model checks, CLI tests, self-hosted smoke checks |
| NixOS module installs the package | implemented | module eval check and NixOS VM install/launch check |
| One target platform `x86_64-linux` | implemented | flake outputs and checks target `x86_64-linux` |
| Flake and NixOS module outputs | implemented | packages, apps, devShell, checks, nixosModules in `flake.nix` |

## Constraints observed

- No web UI, browser frontend, or local HTTP server.
- No editor metadata is written into repository files.
- No implicit formatter, no format-on-save, and no per-keystroke evaluation or nixd queries.
- Actions are explicit and never auto-run.
- Secret files are excluded from repository listing and reading.
- No host rebuild or host switch was performed; the VM check is disposable.
