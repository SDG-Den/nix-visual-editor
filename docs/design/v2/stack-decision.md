# UI Stack Decision

Status: Part 1 decision.

## Decision

Part 1 uses a Rust core with `rnix` and a local web UI served by the Rust binary. The frontend uses DOM, SVG, and plain JavaScript.

## Rationale

- Keeps core and UI in one build path without a native GUI dependency stack in the Nix package.
- Supports canvas or SVG graph rendering, field forms, text editing, file drag and drop, and keyboard alternatives.
- Allows headless model and intent tests without a display server.
- Keeps the JSON model boundary independent so the same core and frontend can be embedded in Tauri or another shell later.

## Part 1 proof

The binary serves the UI on `127.0.0.1`, exposes the document model through JSON endpoints, and opens a browser URL when available. The NixOS module installs the package; no daemon is started.

## Later options

A native shell or Tauri shell can replace the browser window once the core model and interaction protocol are stable.
