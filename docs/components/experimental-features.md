# Experimental Features, Purity, and Evaluation Restrictions

Scope: feature flags that change language surface, purity rules, and evaluation restrictions relevant to flakes. Source: Nix 2.36 Reference Manual, "Experimental features", "Evaluation", "Flakes", "Configuration".

## Experimental feature flags

### Language and syntax affecting

> v1: Feature-gated syntax and builtins show semantic feature badges from the workspace feature set.

> v2: Language-affecting feature flags are workspace or evaluation configuration inspected as static policy state, not nixd semantic enrichment, and raw source fallback is always available.

- `flakes`: enables flakes, flake references, `getFlake`, `parseFlakeRef`, `flakeRefToString`; also enables `fetch-tree`.
  > v1: Feature badge on flake file overview nodes and flake builtin call nodes.
  > v2: `flakes` is a workspace feature flag whose state is static configuration, not a semantic badge on source nodes.
- `fetch-tree`: enables `builtins.fetchTree`; enabling flakes enables it too.
  > v1: Feature badge on fetchTree call nodes and flake input references.
  > v2: `fetch-tree` is a workspace feature flag derived from static configuration, with flake enabling as a static policy relationship.
- `pipe-operators`: enables `|>` and `<|` operators.
  > v1: Feature badge on expression graph operator nodes for pipe operators.
  > v2: `pipe-operators` is a workspace feature flag controlling operator syntax availability, with raw fallback for disabled syntax.
- `ca-derivations`: enables `__contentAddressed` floating content-addressed derivations.
  > v1: Feature badge on derivation field panels with content-addressed attributes.
  > v2: `ca-derivations` is a workspace feature flag shown as static policy metadata rather than a derivation field badge.
- `dynamic-derivations`: enables text-hashing outputs and dependencies on derivation outputs that are themselves derivation outputs; enables related output forms.
  > v1: Feature badge on derivation field panels with dynamic output forms.
  > v2: `dynamic-derivations` is a workspace feature flag shown as static policy metadata for supported output forms.
- `impure-derivations`: enables `__impure = true` derivations.
  > v1: Feature badge on derivation field panels marked impure.
  > v2: `impure-derivations` is a workspace feature flag shown as static configuration state.
- `recursive-nix`: allows builders to call Nix and build derivations recursively.
  > v1: Feature badge on build helper fields that invoke Nix recursively.
  > v2: `recursive-nix` is a workspace feature flag, and recursive-nix detection is not a reliable field badge.
- `verified-fetches`: enables commit signature verification fields in `fetchGit` / `fetchTree`.
  > v1: Feature badge on fetch helper field panels with verification fields.
  > v2: `verified-fetches` is a workspace feature flag shown as static configuration state for fetcher fields.
- `parse-toml-timestamps`: enables TOML timestamp parsing in `builtins.fromTOML`.
  > v1: Feature badge on fromTOML call nodes in the expression graph.
  > v2: `parse-toml-timestamps` is a workspace feature flag shown as static evaluation policy state.
- `git-hashing`: enables Git-hashing content-addressed store objects and `git` output hash mode.
  > v1: Feature badge on hash fields using Git hashing modes.
  > v2: `git-hashing` is a workspace feature flag shown as static policy state for hash format support.
- `fetch-closure`: enables `builtins.fetchClosure`.
  > v1: Feature badge on fetchClosure call nodes in the expression graph.
  > v2: `fetch-closure` is a workspace feature flag shown as static policy state for allowed builtins.
- `blake3-hashes`: enables BLAKE3 hash support.
  > v1: Feature badge on hash fields using BLAKE3 hashes.
  > v2: `blake3-hashes` is a workspace feature flag shown as static policy state for supported hash algorithms.
- `configurable-impure-env`: enables the `impure-env` setting.
  > v1: Feature badge on workspace setting rows for impure-env.
  > v2: `configurable-impure-env` is a workspace configuration flag shown as static evaluation policy state.
- Visual: feature badge on gated syntax and builtins; inactive feature blocks editing with a hint to enable the flag; per-workspace feature set indicator.

### Tooling and store affecting

> v1: Workspace settings reference rows show flags and store features without syntax gating.

> v2: Tooling and store feature flags are workspace or evaluation configuration rows with static policy state, not source syntax nodes or nixd enrichment.

- `nix-command`: enables new `nix` subcommands.
  > v1: Workspace settings reference row and semantic CLI feature badge.
  > v2: `nix-command` is a workspace feature flag controlling CLI availability shown in configuration and actions.
- `auto-allocate-uids`: automatic UID allocation for builds.
  > v1: Workspace settings reference row for build UID allocation.
  > v2: `auto-allocate-uids` is a workspace or evaluation configuration flag shown as static policy state.
- `cgroups`: build execution inside cgroups.
  > v1: Workspace settings reference row for cgroup build execution.
  > v2: `cgroups` is a workspace or evaluation configuration flag shown as static policy state.
- `external-builders`: external builders and sandbox providers.
  > v1: Workspace settings reference row for external builders.
  > v2: `external-builders` is a workspace or evaluation configuration flag shown as static policy state.
- `local-overlay-store`: local overlay store.
  > v1: Workspace settings reference row for local overlay store.
  > v2: `local-overlay-store` is a workspace or evaluation configuration flag shown as static policy state.
- `mounted-ssh-store`: mounted SSH store.
  > v1: Workspace settings reference row for mounted SSH store.
  > v2: `mounted-ssh-store` is a workspace or evaluation configuration flag shown as static policy state.
- `read-only-local-store`: read-only local store parameter.
  > v1: Workspace settings reference row for read-only local store.
  > v2: `read-only-local-store` is a workspace or evaluation configuration flag shown as static policy state.
- Visual: settings reference entries; not syntax-gated.

## Feature configuration sources

- Nix configuration file `nix.conf`: `extra-experimental-features` or `experimental-features`.
  > v1: Workspace settings source row for nix.conf configuration.
  > v2: `nix.conf` is a workspace configuration source row with provenance and state, not a source node.
- Command line: `--extra-experimental-features`, `--experimental-features`.
  > v1: Workspace settings source row for command line flags.
  > v2: Command line flags are workspace configuration source rows with provenance and state.
- Flake `nixConfig`: may set configuration keys, subject to confirmation and allowlist rules.
  > v1: Workspace settings source row for flake nixConfig with confirmation state.
  > v2: Flake `nixConfig` is a workspace configuration source row with confirmation state and opt-in policy, not a source node.
- Visual: effective configuration panel showing each flag's source (default, nix.conf, CLI, flake nixConfig); conflicts highlighted.

## Purity rules

### Pure evaluation mode

> v1: Semantic purity badge on affected expression nodes with raw text fallback for impure calls.

> v2: Pure evaluation mode is a workspace or evaluation policy state with static policy indicators and raw source fallback, not nixd semantic enrichment.

- Flakes evaluate in pure mode by default.
- Restrictions: no mutable filesystem access, no network access during evaluation, impure builtins unavailable, home-relative paths disallowed.
- Impure builtins affected include `builtins.currentSystem`, `builtins.currentTime`, `builtins.getEnv`; `builtins.getFlake` requires a locked reference in pure mode.
- Escape hatch: `--impure` flag or equivalent configuration.
- Visual: purity indicator; inline markers on impure expressions; locked-reference requirement shown on `getFlake`.

### Restricted evaluation mode

> v1: Semantic restricted-path notice and disabled fetch action state on affected nodes.

> v2: Restricted evaluation mode is a workspace or evaluation policy state shown as configuration and action availability, not semantic enrichment, with raw source fallback.

- `restrict-eval` limits filesystem paths accessible during evaluation.
- Fetch builtins that perform network or file reads may be unavailable under restrictions.
- Visual: restricted-path notice; disabled fetch action state.

### Import from derivation control

> v1: Semantic IFD badge and blocked state on affected expression graph read nodes.

> v2: Import from derivation control is a workspace or evaluation policy state configured outside source, not an expression graph semantic badge.

- `allow-import-from-derivation = false` disables IFD.
- Visual: IFD badge and blocked state on affected read calls; see `evaluation-and-imports.md`.

## Editor representation notes
- Detect experimental feature requirements from syntax and builtin usage before evaluation.
- Never silently enable features; show the exact flag and where it is set.
- Show purity mode per workspace and per expression preview.
- Keep feature-gated UI in a disabled state with an explanation instead of hiding it entirely.
