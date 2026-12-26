# devenv

Scope: devenv developer environment configuration model, CLI, and git-hooks integration. Source: devenv README and CLI reference.

## Project files

### `devenv.nix`

> v1: Module function expression node in the file overview with schema-backed devenv option panels.

> v2: Module function expression in the source view with schema-backed devenv option panels.

- Module function, commonly `{ pkgs, lib, config, inputs, ... }: { ... }`.
- Standard module system structure with options and config.
- Visual: devenv module editor; recognized header arguments; option catalog for devenv module set.

### `devenv.yaml`

> v1: File overview node for the non-Nix data file linked to its flake input references.

> v2: External non-Nix data file with devenv input semantics, not a flake input node.

- Inputs and Nixpkgs configuration for the environment.
- Supports pinning and overriding inputs used by the environment.
- Visual: inputs table with follows and overrides; Nixpkgs configuration panel.

### `devenv.lock`

> v1: File overview node for the lock file linked to flake input lock references.

> v2: External data file with devenv lock semantics, not a flake lock file.

- Lock file managed by `devenv update`.
- Visual: lock freshness indicator; update action hint.

## Core options

### Environment

> v1: Containment container for environment, package, and shell script option fields.

> v2: Containment container for option fields, with embedded script editors.

- `env`: environment variable map.
  > v1: Leaf field panel for the environment variable map.
  > v2: Leaf field panel for the environment variable map.
- `packages`: package list from Nixpkgs.
  > v1: Search-first leaf field panel backed by the package catalog.
  > v2: Search-first leaf field backed by the versioned package catalog.
- `enterShell`: shell initialization script.
  > v1: Leaf field panel with an embedded shell editor for shell initialization.
  > v2: Leaf field panel with an embedded shell editor.
- `enterTest`: script run by `devenv test`.
  > v1: Leaf field panel with an embedded shell editor for the test script.
  > v2: Leaf field panel with an embedded shell editor.
- Visual: environment variable table; package picker; embedded shell editors with syntax highlighting.

### Languages

> v1: Containment container for per-language option fields with enable toggles.

> v2: Containment container for per-language option fields with enable toggles from schema.

- `languages.<name>.enable`: enable language support.
  > v1: Schema-backed leaf field panel with a boolean toggle per language.
  > v2: Schema-backed boolean leaf field per language.
- Language-specific options: version, channel, package set, LSP, formatter, linter settings.
- Supported languages include Rust, Python, Go, JavaScript, TypeScript, and many more.
- Visual: language catalog with enable toggles; per-language option forms; toolchain version selector; bundled LSP and formatter badges.

### Services

> v1: Containment container for per-service option fields with enable toggles.

> v2: Containment container for per-service option fields with enable toggles from schema.

- `services.<name>.enable`: enable a service.
  > v1: Schema-backed leaf field panel with a boolean toggle per service.
  > v2: Schema-backed boolean leaf field per service.
- Service-specific options: ports, data directories, credentials, versions.
- Examples: PostgreSQL, Redis, MySQL, MongoDB, Elasticsearch, Caddy.
- Visual: service catalog; enable toggle; port fields with automatic allocation awareness; connection info preview.

### Processes

> v1: Containment container for process command fields with dependency edges.

> v2: Containment container for process schema fields with DAG dependency edges.

- `processes.<name>.exec`: process command.
  > v1: Leaf field panel with a command editor for each process.
  > v2: Leaf field panel with a command editor for each process.
- Process manager features: dependency ordering, restart policies, readiness probes, socket activation, file watching, automatic port allocation.
- Visual: process list; dependency graph; restart and readiness controls; command editor; allocated port preview.

### Tasks

> v1: Containment container for task command fields with a task DAG view.

> v2: Containment container with task schema entries and DAG edges.

- `tasks.<name>.exec`: task command.
  > v1: Leaf field panel with a command editor for each task.
  > v2: Leaf field panel with a command editor for each task.
- Features: DAG execution, caching, parallel runs, namespaces.
- Visual: task DAG editor; task fields for exec, dependencies, caching; run order preview.

### Scripts

> v1: Containment container for named script command fields.

> v2: Containment container for named script schema fields.

- `scripts.<name>.exec`: named script executed inside the environment with access to environment packages.
  > v1: Leaf field panel with a shell snippet editor for each script.
  > v2: Leaf field panel with a shell snippet editor for each script.
- Visual: script list; shell snippet editor; run action hint.

### Outputs

> v1: Containment container for packaged output fields with builder selection.

> v2: Containment container for packaged output schema fields.

- `outputs.<name>`: packaged applications using language-specific output builders.
  > v1: Leaf field panel with a language output builder picker.
  > v2: Leaf field panel with a language output builder picker from schema.
- Example patterns: `config.languages.rust.import`, `config.languages.python.import`.
- Visual: output table; language output builder picker; package path preview.

### Containers

> v1: Containment container for OCI container definition fields.

> v2: Containment container for OCI container schema fields.

- `containers.<name>`: OCI container definitions built from the environment.
  > v1: Nested containment container of image metadata, entrypoint, and copy fields.
  > v2: Nested containment container of image metadata, entrypoint, and copy fields.
- Visual: container list; image metadata form; entrypoint and copy list.

### Composition

> v1: Containment container for module imports, profiles, inputs, and secrets integration.

> v2: Containment container for module composition fields.

- `imports`: include reusable devenv modules.
  > v1: Module inclusion edges in the file overview driven by the imports list.
  > v2: Module inclusion edges in the file overview driven by imports list rows.
- `profiles`: variant environments activated with `--profile`.
  > v1: Leaf field panel for profile definitions with activation metadata.
  > v2: Module containers or expressions for profile environments, not leaf fields.
- `inputs`: pinned Nix dependencies available through config.
  > v1: File overview flake input nodes for pinned dependencies.
  > v2: External devenv input entries with devenv lock semantics, not flake input nodes.
- `secret spec`: declarative secrets integration where configured.
  > v1: Schema-backed leaf panel for declarative secret definitions.
  > v2: Schema-backed leaf panel for declarative secret definitions with reference edges.
- Visual: module import list; profile switch matrix; inputs panel.

### Git hooks

> v1: Containment container for git-hooks option fields with schema-backed hook panels.

> v2: Containment container for hook schema fields with explicit DAG edges.

- `git-hooks.hooks.<name>`: per-hook options backed by the git-hooks / pre-commit-hooks.nix integration.
  > v1: Nested containment container of per-hook option fields.
  > v2: Nested containment container of per-hook option fields.
- Common: enable toggles, package overrides, settings.
- `git-hooks.package`: choose prek or pre-commit.
  > v1: Search-first leaf field panel for the prek or pre-commit package choice.
  > v2: Search-first leaf field for the closed prek or pre-commit choice.
- Visual: hook table grouped by language; enable toggles; package selector; settings form.

## CLI surface

### Commands

> v1: Command palette entries with previews and no automatic execution.

> v2: Action-layer command builders with raw fallback and previews, never executed automatically.

- `devenv init`: scaffold `devenv.yaml`, `devenv.nix`, and `.gitignore`.
  > v1: Command palette entry for scaffolding project files.
  > v2: Action-layer command builder for scaffolding project files, with raw fallback.
- `devenv generate`: generate configuration with AI.
  > v1: Command palette entry for generating configuration.
  > v2: Action-layer command builder for generating configuration, with raw fallback.
- `devenv shell`: activate environment.
  > v1: Command palette entry for activating the environment.
  > v2: Action-layer command builder for activating the environment, with raw fallback.
- `devenv update`: update `devenv.lock`.
  > v1: Command palette entry for updating the lock file.
  > v2: Action-layer command builder for updating the lock file, with raw fallback.
- `devenv search`: search packages and options.
  > v1: Command palette entry for searching packages and options.
  > v2: Action-layer command builder for searching packages and options, with raw fallback.
- `devenv info`: environment facts.
  > v1: Command palette entry for environment facts.
  > v2: Action-layer command builder for environment facts, with raw fallback.
- `devenv up`, `devenv processes`: process control.
  > v1: Command palette entry for process control.
  > v2: Action-layer command builder for process control, with raw fallback.
- `devenv tasks`: run tasks.
  > v1: Command palette entry for running tasks.
  > v2: Action-layer command builder for running tasks, with raw fallback.
- `devenv test`: run `enterTest`.
  > v1: Command palette entry for running the test script.
  > v2: Action-layer command builder for running the test script, with raw fallback.
- `devenv container`: build, copy, run containers.
  > v1: Command palette entry for container operations.
  > v2: Action-layer command builder for container operations, with raw fallback.
- `devenv inputs`: add inputs.
  > v1: Command palette entry for adding inputs.
  > v2: Action-layer command builder for adding inputs, with raw fallback.
- `devenv repl`: inspect configuration.
  > v1: Command palette entry for inspecting configuration.
  > v2: Action-layer command builder for inspecting configuration, with raw fallback.
- `devenv build`, `devenv eval`: build or evaluate attributes.
  > v1: Command palette entry for building or evaluating attributes.
  > v2: Action-layer command builder for building or evaluating attributes, with raw fallback.
- `devenv gc`, `devenv direnvrc`, `devenv lsp`, `devenv mcp`, `devenv version`.
  > v1: Command palette entries for maintenance, integration, and version commands.
  > v2: Action-layer command builders for maintenance, integration, and version commands, with raw fallback.
- Visual: command palette entries with previews; never run mutating commands automatically.

### CLI overrides

> v1: Override builder form with typed option autocomplete and profile picker.

> v2: Action-layer override builder form with typed option suggestions and raw fallback, not a source field.

- `--from`: use configuration from path or flake reference.
  > v1: Override builder field for the configuration source path or flake reference.
  > v2: Action-layer override builder field for configuration source path or flake reference, with raw fallback.
- `-o`, `--override-input NAME URI`: override inputs.
  > v1: Override builder field for input overrides.
  > v2: Action-layer override builder field for input overrides, with raw fallback.
- `-O`, `--option OPTION:TYPE VALUE`: typed option override; types include string, int, float, bool, path, pkg, pkgs; `pkg` list appends, `pkgs!` replaces.
  > v1: Search-first override builder field with typed option autocomplete.
  > v2: Action-layer override builder for typed option overrides using catalog suggestions, append or replace semantics, and raw fallback.
- `-P`, `--profile`: activate profiles.
  > v1: Override builder profile picker.
  > v2: Action-layer override builder profile picker over known profiles, with raw fallback.
- `-c`, `--clean`: start clean environment.
  > v1: Override builder toggle for starting a clean environment.
  > v2: Action-layer override builder boolean toggle for starting a clean environment.
- Visual: override builder form; typed option autocomplete; profile picker.

## Editor representation notes
- Treat `devenv.nix` as a module with devev option catalog and dedicated language, service, process, task, and script editors.
- Show process and task dependency DAGs explicitly.
- Integrate git-hooks option schema; use `pre-commit-hooks.nix.md` components.
- Show whether values come from base config, profile, CLI override, or imports.
