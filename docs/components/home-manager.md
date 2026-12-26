# Home Manager

Scope: Home Manager configuration model, integration modes, and common option groups. Source: Home Manager manual and README.

## Integration modes

### Standalone configuration

> v1: File overview entry point node with schema-backed identity leaf fields.

> v2: Expression entry point node for the `homeManagerConfiguration` call, with module list and extraSpecialArgs as call arguments.

- Entry function: `home-manager.lib.homeManagerConfiguration { pkgs; modules; extraSpecialArgs; }`.
- Flake output convention: `homeConfigurations.<name>`.
- CLI: `home-manager switch --flake .#<name>`.
- Visual: standalone configuration builder; user identity fields; activation package preview.

### NixOS module integration

> v1: Module inclusion edge in the file overview with schema-backed panels for users and shared options.

> v2: Module inclusion edge in the file overview, with user and shared option fields in module containers rather than on the edge.

- Import `home-manager.nixosModules.home-manager`.
- Configure users via `home-manager.users.<name> = { ... };`.
- Shared settings: `home-manager.sharedModules`, `home-manager.extraSpecialArgs`, `home-manager.useGlobalPkgs`, `home-manager.useUserPackages`, `home-manager.backupFileExtension`, `home-manager.verbose`.
- Visual: per-user tabs; shared modules panel; global pkgs toggle; backup extension field.

### nix-darwin integration

> v1: Module inclusion edge in the file overview with schema-backed option panels and platform metadata.

> v2: Module inclusion edge in the file overview, with platform metadata in the inspector and option panels in module containers.

- Import the Home Manager darwin module from the Home Manager flake.
- Configure users through the darwin-integrated Home Manager options.
- Visual: integration mode badge; darwin platform indicator.

## Module structure

### Home Manager module

> v1: Module function expression node with schema-backed leaf panels for imports, options, and config.

> v2: Module function expression node with module-system arguments and file overview edges for imports.

- Standard module system function or attribute set.
- Common arguments: `config`, `options`, `lib`, `pkgs`.
- Fields: `imports`, `options`, `config`, and direct option definitions.
- Visual: same module editor as `modules.md`, with Home Manager option catalog attached.

### Module header options

> v1: Schema-backed leaf field panel for Home Manager identity options.

> v2: Leaf panel for Home Manager identity options whose values belong to the module container.

- `home.username`: user name string.
  > v1: Schema-backed leaf field panel for the username option.
  > v2: Leaf field row for the username option.
- `home.homeDirectory`: absolute home path.
  > v1: Schema-backed leaf field panel for the home directory path option.
  > v2: Leaf field row for the home directory path with file picker.
- `home.stateVersion`: required release version string for compatibility.
  > v1: Schema-backed leaf field panel with semantic migration warning for the state version.
  > v2: Leaf field row for the state version, with migration warnings as versioned catalog or validation diagnostics.
- Visual: identity section at top of standalone configurations; stateVersion migration warning.

## Common option groups

### Packages and environment

> v1: Containment container for packages and environment option fields.

> v2: Containment container for option fields, with package catalog and environment tables.

- `home.packages`: packages installed into user profile.
  > v1: Search-first leaf field panel backed by the package catalog.
  > v2: Search-first leaf field row backed by the versioned package catalog.
- `home.sessionVariables`: session environment variables.
  > v1: Leaf field panel for the session variable map.
  > v2: Leaf field panel for the session variable map, distinct from sessionSearchVariables.
- `home.sessionPath`: session PATH additions; also `home.sessionSearchVariables`.
  > v1: Leaf field panel for session path additions with search-first path values.
  > v2: Leaf field panel for session path additions, with sessionSearchVariables as a distinct field and search-first path values.
- `home.shellAliases`: shell aliases map.
  > v1: Leaf field panel for the shell alias map.
  > v2: Leaf field panel for the shell alias map.
- Visual: package picker list; environment variable table; shell alias table; shell-specific grouping.

### Files and XDG directories

> v1: Containment container for file and XDG directory option fields.

> v2: Containment container for file and XDG option fields.

- `home.file.<name>`: file management entries; common fields `source`, `text`, `target`, `executable`, `recursive`, `onChange`, `enable`.
  > v1: Leaf field panel for file entries with dual-mode structured and raw expression fields.
  > v2: Leaf field panel for file entries with source, text, target, and related fields as dual-mode structured or expression rows.
- `xdg.enable`: enable XDG base directory management.
  > v1: Leaf field panel with a boolean toggle for XDG management.
  > v2: Boolean leaf field row with a toggle for XDG management.
- `xdg.configFile.<name>`, `xdg.dataFile.<name>`, `xdg.cacheFile.<name>`, `xdg.stateFile.<name>`: managed XDG files.
  > v1: Leaf field panel for managed XDG files with target path preview.
  > v2: Leaf field panel for managed XDG files with derived target path previews.
- Visual: file table with source or text mode; target path preview; executable toggle; XDG category tabs.

### Programs and services

> v1: Containment container for program, service, and user unit option fields.

> v2: Containment container for option fields, with program and service modules as module containers or expressions.

- `programs.<name>`: per-program configuration modules, commonly with `enable` toggle and program-specific options.
  > v1: Nested containment container of per-program option fields with enable toggle.
  > v2: Nested module container or expression value for per-program options, with enable toggle from option type.
- `services.<name>`: user service modules, commonly with `enable` toggle and service configuration.
  > v1: Nested containment container of per-service option fields with enable toggle.
  > v2: Nested module container or expression value for per-service options, with enable toggle from option type.
- `systemd.user.services.<name>` and timers: user systemd units.
  > v1: Containment container for user systemd unit fields with dependency reference edges.
  > v2: Module containers or expressions for user systemd units, with dependency reference edges.
- `launchd.agents.<name>`: macOS user agents where supported.
  > v1: Containment container for macOS user agent fields with plist preview.
  > v2: Module containers or expressions for macOS user agents, with plist previews as derived inspector output.
- Visual: program and service browser; enable toggle rendered from option type; service dependency preview; unit file preview.

### Session and activation

> v1: Containment container for session and activation option fields.

> v2: Containment container for session and activation option fields.

- `home.activation.<name>`: activation phase script entries.
  > v1: Leaf field panel for activation script entries with ordering metadata.
  > v2: Expression or DAG node in the activation order schema, not a plain leaf field.
- `home.sessionVariables` and shell integration options.
  > v1: Leaf field panel for session variables and shell integration with reference links.
  > v2: Leaf field panel for session variables and shell integration with reference links.
- Visual: activation order list; shell init preview; side-effect warning on activation scripts.

## Option catalog behavior

- Options are extensive and module-defined; discovery and search are core editor features.
  > v1: Catalog entries populate search-first fields and schema-backed leaf panels.
  > v2: Versioned option catalog entries populate search-first fields and leaf panels with provenance and state.
- Option search by name, type, and description; inline docs from option declarations.
  > v1: Option metadata enriches search-first leaf fields and the inspector.
  > v2: Option catalog metadata enriches search-first fields and the inspector with provenance and state.
- Option definition locations and declaration sources shown per field.
  > v1: Definition and declaration links attach to leaf fields through semantic enrichment.
  > v2: Definition and declaration links resolve through the project semantic view to source anchors with provenance and state.
- Visual: searchable option browser; type-driven forms from `types-library.md`; defining module links.

## Editor representation notes
- Recognize `homeConfigurations.<name>` in flakes and `home-manager.users.<name>` in NixOS configurations as entry points.
- Render `programs.*` and `services.*` modules with enable toggles and structured options.
- Show integration mode and required entry-point options before editing.
- Keep `home.file` and XDG file entries dual-mode: structured path fields or raw Nix expressions.
