# Nix Visual Editor: Visual Editor Rework Plan

Status: active implementation plan.

Authority: `docs/design/v2/README.md`, `docs/design/v2/stack-decision.md`, and the user's running-app review.

## Goal

Make the visual editor canvas the primary product surface before expanding capability. Fix the view scope, the `flake.lock` handling defect, and the raw text editor's missing syntax and LSP feedback.

## Work packages

| ID | Work | Owner | Paths |
|----|------|-------|-------|
| VE-01 | Per-file Canvas: spatial node and edge canvas, containers, leaf panels, field rows, expression nodes, collapse/expand, zoom, pan, drag/drop, inspector edit actions | UI sub-agent | `crates/nve-ui/` |
| VE-02 | Repository-level navigation: Editor, Overview, Project, Actions as top-level sections; per-file tabs limited to Canvas and Raw text | UI sub-agent | `crates/nve-ui/` |
| VE-03 | flake.lock: remove from Nix file list, reject non-.nix model loads in core, route lock selections to Project | core and UI sub-agents | `crates/nve-edit/`, `crates/nve-ui/` |
| VE-04 | Raw text syntax highlighting: rnix token ranges with highlight kinds and tests | syntax sub-agent | `crates/nve-syntax/` |
| VE-05 | nixd raw-text LSP: diagnostics with byte ranges, corrected completion position conversion, hover text, explicit states | tooling sub-agent | `crates/nve-tooling/` |
| VE-06 | Raw text integration: apply syntax highlight tags, show nixd diagnostics, explicit completion and hover actions, keep plain fallback | UI integration | `crates/nve-ui/` |
| VE-07 | Verification: workspace tests, GTK UI tests, smoke run, view placement and flake.lock regression checks, acceptance update | orchestrator | repo checks and acceptance doc |

## Acceptance

1. Selecting a `.nix` file opens the per-file Canvas by default. Structure and Expression are not separate card-list tabs.
2. Overview, Project, and Actions switch as repository-level sections, not per-file tabs.
3. `flake.lock` is not shown as a Nix file and never produces Nix parse diagnostics. Lock data remains in Project.
4. Canvas renders a spatial graph with nodes, links, pan/zoom, collapse/expand, selection, file-drop on fields, and inspector edit controls.
5. Raw text applies syntax highlighting from `rnix` token spans and exposes explicit nixd diagnostics, completion, and hover states.
6. `nix develop .# -c cargo test --workspace` passes, `nix flake check --cores 1` passes, and `nix develop .# -c xvfb-run -a nix run .# -- --smoke .` exits 0.
