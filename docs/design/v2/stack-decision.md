# UI Stack Decision

Status: Part 1 decision.

## Decision

Part 1 uses a Rust core with `rnix` and a GTK4 local UI using `libadwaita` through the Rust GTK bindings. The application is a local desktop process with direct repository filesystem access. There is no browser frontend and no local HTTP server.

## Rationale

- Matches the ojuny local UI convention: Rust with GTK for local applications; Go web UI is reserved for applications that are specifically web UIs.
- Gives the UI direct local filesystem access for repository files, watchers, and file drop.
- Keeps the core language model, edit engine, persistence, and tooling in Rust with an in-process view-model boundary.
- Uses native GTK widgets for forms, text editing, file dialogs, drag and drop, and keyboard access.
- Supports custom drawing for structural and graph views inside the same application process.
- Keeps GTK dependencies in the UI crate and `package.nix`, with core crates independent of UI dependencies.
- Supports headless model and intent tests without a display server, with GUI tests under `xvfb-run`.

## Part 1 proof

The application opens a GTK4 window and loads the target repository directly. It exposes no HTTP server and launches no browser. The NixOS module installs the package; no daemon is started.

## Later options

None for the UI stack in Part 1. Future UI changes remain within the Rust and GTK local UI convention unless the user changes the stack decision.
