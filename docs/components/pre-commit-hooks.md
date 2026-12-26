# pre-commit-hooks.nix / git-hooks.nix

Scope: Nix integration for pre-commit style git hooks. Source: cachix/pre-commit-hooks.nix (now also named git-hooks.nix) README, flake.nix, and flake-parts template.

## Integration surfaces

### `run` library function

> v1: `run` renders as an expression graph call node with `src`, `hooks`, and settings field panels.

> v2: `run` renders as an expression graph call node with `src`, `hooks`, and settings containers and a derived result artifact.

- Form: `inputs.git-hooks.lib.<system>.run { src = ./.; hooks = { ... }; ... }`.
- Returns a `pre-commit-check` derivation/value with:
  - `formatter`: formatter wrapper for `nix fmt` use.
  - `shellHook`: shell hook installing hooks and providing pre-commit executable.
  - `enabledPackages`: build inputs for enabled hook tooling.
- Visual: `run` call editor with src, hooks, and settings sections; result artifact chips.

### Flake outputs

> v1: Flake outputs render as file overview links from the flake node to checks and formatters.

> v2: Flake outputs render in the flake output semantic view and action layer, not as file overview links.

- `lib.<system>.run`: hook runner per system.
- `flakeModule`: flake-parts module.
- `templates.default`: flake-parts and nixpkgs-fmt template.
- `checks.<system>.pre-commit-check`: check derivation in examples.
- `devShells`: optional dev shell with shellHook.
- `legacyPackages` and `packages`: exposed tooling.
- Visual: output wiring preview for checks, formatter, and devShell.

### flake-parts module

> v1: The flake-parts module renders as a schema-backed `perSystem.pre-commit` containment container.

> v2: The flake-parts module renders as source containers for `perSystem.pre-commit` with hook fields and generated check and formatter outputs in the semantic view.

- Import `inputs.git-hooks-nix.flakeModule` in `imports`.
- Configure under perSystem `pre-commit.settings.hooks.<name>`.
- Auto-configures `checks.<system>.pre-commit` and `formatter.<system>` for enabled hooks.
- Other perSystem options and values: `pre-commit.settings.enabledPackages`, `pre-commit.shellHook`, `pre-commit.formatter`, `pre-commit.devShell`.
- Exclude a hook from `nix fmt` with `pre-commit.settings.hooks.<name>.formatter = false`.
- Visual: flake-parts panel; hooks list; generated check and formatter links.

### devenv integration

> v1: `git-hooks` in `devenv.nix` renders as a schema-backed containment container with a grouped hook table.

> v2: `git-hooks` in `devenv.nix` renders as a source container with a hook table grouped by language.

- `git-hooks.hooks.<name>`: hook configuration inside `devenv.nix`.
- `git-hooks.package`: select prek or upstream pre-commit; prek is default in the devenv example.
- Visual: hook table grouped by language; package selector.

## Hook options

### Hook entry fields

> v1: Hook entries render as schema-backed leaf field panels with typed fields and search-backed selectors.

> v2: Hook entries render as schema-backed containers or leaf fields with typed and raw inputs.

- `enable`: enable hook.
- `name`: display name in report table.
- `entry`: command to execute; mandatory for custom hooks.
- `files`: regex pattern of files to run on.
- `types`: pre-commit file types.
- `types_or`: pre-commit file types matching any.
- `excludes`: list of regex exclusions.
- `language`: hook language; `"system"` or newer `"unsupported"` means tools are provided externally through Nix.
- `pass_filenames`: whether to pass changed filenames to command.
- `stages`: git hook stages, for example `pre-commit`, `pre-push`; default `pre-commit`.
- `require_serial`: run serially where supported.
- `always_run`: run even when no matching files.
- `verbose`: verbose output.
- `args`: extra arguments.
- `package`: package override for tooling.
- `packageOverrides`: attribute set of package overrides for multi-package hooks.
- `settings`: hook-specific settings exposed by the hook module.
- Visual: hook form with fields rendered from pre-commit schema; language selector with system/unsupported note; file type and stage pickers.

### Global run settings

> v1: Global run settings render as a schema-backed container with leaf option field panels.

> v2: Global run settings render as a schema-backed source container with leaf fields for run options.

- `src`: source tree to install hooks into.
- `hooks`: hook definitions.
- `default_stages`: default stages for hooks.
- `settings`: module settings including enabledPackages and hook defaults.
- `package`: pre-commit implementation package.
- Visual: global settings panel; stage defaults.

### Custom hooks

> v1: Custom hooks render as schema-backed expression graph nodes with schema fields and raw text fallback.

> v2: Custom hooks render as schema containers or fields with raw fallback for regex and command inputs.

- Defined with the same schema as built-in hooks.
- Example fields: `enable`, `name`, `entry`, `files`, `types`, `excludes`, `language`, `pass_filenames`, `stages`.
- Visual: custom hook builder with raw schema fallback.

## Built-in hook catalog

- Catalog organized by language and domain: Ansible, C, C++, C#, Objective-C, Clojure, Crystal, CUE, Dart, Dhall, Dockerfile, EditorConfig, Elm, Elixir, Fortran, Git, Go, Haskell, HTML, Java, JavaScript, TypeScript, JSON, Julia, LaTeX, link checkers, Lua, Markdown, Nix, Nushell, OCaml, PHP, PureScript, Python, R, Rego, Rust, secret detection, Shell, spell checkers, Terraform, TOML, Typst, YAML, and various general hooks.
  > v1: Hook domains render as search-backed catalog groups with enable toggles and schema forms.
  > v2: Hook domains render as read-only catalog groups with search choices and no source anchors.
- Nix hooks include `alejandra`, `deadnix`, `flake-checker`, `nil`, `nixf-diagnose`, `nixfmt`, `nixpkgs-fmt`, `statix`.
  > v1: Nix hooks render as schema-backed catalog entries with package overrides and settings forms.
  > v2: Nix hooks render as read-only catalog entries with search choices and optional package override fields.
- Visual: catalog browser grouped by language; enable toggles; package overrides; settings forms.
  > v1: The catalog browser renders as semantic enrichment search over hook definitions grouped by language.
  > v2: The catalog browser renders as read-only catalog metadata with search choices grouped by language.

## Generated configuration and behavior

- Generates `.pre-commit-config.yaml`; examples tell users to add it to `.gitignore`.
  > v1: Generated configuration renders as a file overview preview edge and expression graph output.
  > v2: Generated `.pre-commit-config.yaml` renders as a derived or action output with provenance and state, not as a file overview edge.
- `nix flake check` runs hooks in a sandbox with read-only filesystem and no network, which is unsuitable for auto-fixing formatters or network-dependent hooks.
  > v1: The flake check sandbox limitation renders as a semantic warning panel.
  > v2: The flake check sandbox limitation renders as an inspector note, not a source warning.
- Preferred auto-fix path: `nix develop -c pre-commit run -a` or `nix fmt`.
  > v1: Auto-fix commands render as expression graph command hints and search fields.
  > v2: Auto-fix commands render as action-layer commands, not expression graph hints.
- Language `system` and `unsupported` are functionally equivalent; default may depend on pre-commit version.
  > v1: Language equivalence renders as schema-backed notes on hook language fields.
  > v2: Language equivalence renders as an inspector or catalog note on the language field.
- Visual: generated config preview; sandbox limitations notice; formatter wiring preview.

## Editor representation notes
- Render hook configuration as a searchable catalog with enable toggles and per-hook forms.
- Distinguish check-only hooks from formatters in status and actions.
- Show whether each hook is packaged by Nix or relies on external tools.
- Link flake-parts, devenv, and standalone `run` usages to shared hook schemas.
