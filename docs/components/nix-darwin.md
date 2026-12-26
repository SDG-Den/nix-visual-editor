# nix-darwin

Scope: macOS system configuration using the Nix module system. Source: nix-darwin README and module documentation.

## Flake integration

### `darwinSystem`

> v1: Flake output entry point expression node with schema-backed module and specialArgs fields.

> v2: Expression node and flake output entry point for `darwinConfigurations.<hostname>` in the project semantic view, not a file overview node.

- Form: `nix-darwin.lib.darwinSystem { modules = [ ... ]; specialArgs = { ... }; }`.
- Flake output convention: `darwinConfigurations.<hostname>`.
- Flake inputs passed through `specialArgs` are available as module arguments.
- Template: `nix flake init -t nix-darwin/master` or a release branch.
- Visual: darwin configuration node; module list; specialArgs editor; hostPlatform indicator.

### Host platform

> v1: Schema-backed leaf field panel for host platform with a platform picker.

> v2: Leaf field panel for host platform with platform suggestions and raw fallback.

- `nixpkgs.hostPlatform` sets system, for example `"aarch64-darwin"`.
  > v1: Search-first leaf field panel for the host platform option.
  > v2: Search-first leaf field for host platform when the platform catalog is known, otherwise typed or raw fallback.
- Visual: platform picker with Apple silicon and Intel options; release compatibility note.

### Rebuild command

> v1: Command palette entry with a command hint panel and no automatic execution.

> v2: Action-layer command builder with raw fallback and no automatic execution.

- `darwin-rebuild switch` applies configuration.
  > v1: Command palette hint for the darwin rebuild switch action.
  > v2: Action palette entry for applying configuration, never executed automatically.
- Bootstrap via `nix run nix-darwin/master#darwin-rebuild -- switch` before installation.
  > v1: Command palette hint for bootstrapping darwin-rebuild.
  > v2: Action palette entry for bootstrapping darwin-rebuild.
- Visual: command hint panel; never execute rebuild automatically.

## Module model

- Uses standard Nix module system (see `modules.md`).
  > v1: Module function expression node with module argument scope links.
  > v2: Module function expression node with module arguments recognized in known module contexts.
- Module arguments commonly include `pkgs`, `lib`, `config`, `options`, and flake inputs provided via `specialArgs`.
  > v1: Function pins for module arguments linked to lexical and module scope.
  > v2: Function parameters and module-system arguments from specialArgs, not lexical bindings.
- Module fields: `imports`, `options`, `config`, direct option definitions.
  > v1: Containment container with schema-backed leaf panels for module fields.
  > v2: Containment container with schema-backed leaf panels for module fields and file overview edges for imports.
- Visual: module editor with recognized header arguments; option path completion from nix-darwin option catalog.

## Option groups

### System defaults

> v1: Containment container for macOS defaults domains with schema-backed key panels.

> v2: Containment container for option fields, with defaults domains as schema-backed key panels.

- `system.defaults.*`: macOS defaults domains, for example global, dock, finder, screenshots, and application-specific defaults.
  > v1: Nested containment container for defaults domains with schema-backed key fields.
  > v2: Nested containment container for defaults domains with schema-backed key fields, and generated defaults previews as derived values.
- Keys map to domain preferences; value types vary by key.
- Visual: domain tree; key/value rows; type-specific controls for booleans, numbers, strings, and lists; generated `defaults write` preview.

### Packages and programs

> v1: Containment container for package, program, and service option fields.

> v2: Containment container for option fields, with package, program, and service schema panels.

- `environment.systemPackages`: system-level packages.
  > v1: Search-first leaf field panel backed by the package catalog.
  > v2: Search-first leaf field backed by the versioned package catalog.
- `programs.<name>`: program modules with enable options and program settings.
  > v1: Nested containment container of program option fields with enable toggle.
  > v2: Nested containment container of program option fields with enable toggle from option type.
- `services.<name>`: service modules.
  > v1: Nested containment container of service option fields with enable toggle.
  > v2: Nested containment container of service option fields with enable toggle from option type.
- Visual: package picker; program enable toggles; service configuration forms.

### Homebrew

> v1: Containment container for Homebrew tap, formula, and cask fields.

> v2: Containment container for option fields, with specialized brew and cask tables.

- `homebrew.*`: Homebrew integration options for taps, brews, casks, masApps, and activation behavior where supported.
  > v1: Containment container with specialized brew and cask tables.
  > v2: Containment container with specialized brew and cask tables from the Homebrew schema, with runtime activation notes in the inspector.
- Visual: brew and cask tables with package name completion; tap list; activation behavior controls.

### Nix management

> v1: Containment container for Nix installation and daemon option fields.

> v2: Containment container for option fields, with schema-backed installation and settings fields.

- `nix.*`: configure the Nix installation managed by nix-darwin, including settings and daemon options where provided.
  > v1: Containment container with schema-backed Nix package and settings fields.
  > v2: Containment container with schema-backed Nix package and settings fields.
- Example: `nix.package = pkgs.lix` to use Lix.
- Visual: Nix package selector; settings table; daemon and settings preview.

### Users and launchd

> v1: Containment container for user and launchd option fields.

> v2: Containment container for option fields, with per-user and launchd schema panels.

- `users.users.<name>`: user definitions.
  > v1: Nested containment container of per-user option fields.
  > v2: Nested containment container of per-user option fields.
- `launchd.*`: launch agents and daemons, including user agents.
  > v1: Containment container with specialized launchd entry panels.
  > v2: Containment container with specialized launchd entry panels and derived plist previews.
- Visual: user table; launchd entry editor with label, program arguments, environment variables, schedule or keepalive fields, and plist preview.

### Networking and security

> v1: Containment container for networking and security option fields.

> v2: Containment container for option fields, with schema-backed network and security fields.

- `networking.*`: hostname and network settings.
  > v1: Containment container with schema-backed network setting fields.
  > v2: Containment container with schema-backed network setting fields.
- `security.*`: macOS security settings where exposed.
  > v1: Containment container with schema-backed security setting fields.
  > v2: Containment container with schema-backed security setting fields.
- Visual: grouped system settings with platform applicability badges.

### State version

> v1: Schema-backed leaf field panel for state version with semantic migration warning.

> v2: Leaf field panel for state version, with migration warnings as versioned catalog or validation diagnostics.

- `system.stateVersion`: release version used for compatibility defaults.
  > v1: Search-first leaf field panel for the state version option.
  > v2: Search-first leaf field for the state version option, with migration warnings as catalog or validation diagnostics.
- Visual: release selector; migration warning when missing or changed.

## Discovery tooling

- `darwin-help`: opens local reference documentation.
  > v1: Semantic enrichment link for local option docs in the inspector.
  > v2: Action-layer inspector help entry for external local documentation, not source semantic enrichment.
- `man 5 configuration.nix`: manual page for configuration options.
  > v1: Semantic enrichment link to the configuration manual topic.
  > v2: Inspector help link to the external configuration manual page, not source semantic enrichment.
- Visual: option docs popover sourced from local option metadata; link to manual page topic.

## Editor representation notes
- Use Nix module option forms for `system.defaults`, `homebrew`, and `launchd` specialized tables.
- Show macOS-only applicability and deprecation notes on options.
- Keep host platform, stateVersion, and flake input arguments prominent.
- Never run `darwin-rebuild` from the editor without explicit user action.
