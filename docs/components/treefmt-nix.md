# treefmt-nix

Scope: Nix module and library for configuring treefmt multi-language formatting. Source: treefmt-nix README.

## Integration surfaces

### Library functions

> v1: Library entry points render as expression graph call nodes with a usage pattern selector.

> v2: Library entry points render as expression graph call nodes, while `lib.all-modules` is a value reference and not a call node.

- `lib.evalModule pkgs module`: evaluate a treefmt config module for a package set.
- `lib.mkWrapper pkgs config`: build a wrapped `treefmt` derivation directly.
- `lib.mkConfigFile`: generate configuration file helper.
- `lib.all-modules`: formatter module set.
- Visual: usage pattern selector for flake, flake-parts, and non-flake projects.

### Flake output integration

> v1: Flake formatter and check wiring renders as file overview edges from the flake node.

> v2: Flake formatter and check wiring renders in the flake output semantic view or as an action, not file overview edges.

- `formatter.<system>` set to `treefmtEval.<system>.config.build.wrapper`.
- `checks.<system>.formatting` set to `treefmtEval.<system>.config.build.check self`.
- `nix fmt` runs the formatter; `nix flake check` runs the formatting check.
- Visual: generated flake output preview; formatter and check links.

### flake-parts module

> v1: The flake-parts module renders as a schema-backed `perSystem.treefmt` containment container.

> v2: The flake-parts module renders as a source container for `perSystem.treefmt` with schema-backed fields.

- Import `inputs.treefmt-nix.flakeModule` in `imports`.
- Configure under `perSystem.treefmt = { ... }`.
- Visual: flake-parts integration panel; perSystem treefmt node.

## Configuration options

### Project root

> v1: `projectRootFile` renders as a leaf field panel with a path search field and resolved root preview.

> v2: `projectRootFile` renders as a path field in a leaf panel with a file picker and resolved root preview.

- `projectRootFile`: file used to locate project root, for example `flake.nix` or `.git/config`.
- Visual: root file picker; resolved project root preview.

### Program modules

> v1: `programs.<formatter>` entries render as schema-backed leaf panels with a searchable formatter catalog.

> v2: `programs.<formatter>` entries render as schema-backed leaf panels with formatter catalog search.

- `programs.<formatter>.enable`: enable a built-in formatter module.
- `programs.<formatter>.package`: override the formatter package.
- Supported program names correspond to entries in treefmt-nix `programs/` directory, 100+ formatters including `nixfmt`, `nixpkgs-fmt`, `alejandra`, `deadnix`, `statix`, `gofmt`, `rustfmt`, `black`, `ruff`, `prettier`, `shellcheck`, `shfmt`, `terraform`, `taplo`, `yamllint`, `prettier`, `biome`.
- Visual: formatter catalog with enable toggles; package override field; formatter language grouping; version preview.

### Formatter settings

> v1: `settings.formatter.<name>` entries render as schema-backed child containers with command, option, include, and exclude fields.

> v2: `settings.formatter.<name>` entries render as schema-backed containers with options, includes, and excludes fields in panels.

- `settings.formatter.<name>`: per-formatter configuration.
- Common fields: `command`, `options`, `includes`, `excludes`.
- Custom formatter entry: set `command`, `options`, `includes`, `excludes` directly under `settings.formatter.<name>`.
- `settings.global.includes`, `settings.global.excludes`: global file selection filters.
- Visual: per-formatter table with include and exclude patterns, command, and argument list; glob preview; custom formatter builder.

### Custom formatters

> v1: Custom formatter entries render as schema-backed expression graph nodes with command and pattern fields.

> v2: Custom formatter attrsets render as containers with raw field fallback for command, options, includes, and excludes.

- Form: `settings.formatter.<name> = { command = "..."; options = [ ... ]; includes = [ ... ]; excludes = [ ... ]; };`.
- Visual: command field with interpolated package path support; argument list; include and exclude pattern editor.

## Evaluation results

### Build outputs

> v1: `config.build` outputs render as file overview reference nodes with derivation and command previews.

> v2: `config.build` outputs render as derived values with provenance and state, not file overview nodes.

- `config.build.wrapper`: wrapped treefmt package.
- `config.build.check src`: derivation that checks formatting of a source tree.
- Visual: available output chips; derivation preview; check command preview.

### Supported formatter catalog

> v1: The formatter catalog provides search-backed schema enrichment for formatter modules and maintainer metadata.

> v2: The formatter catalog renders as read-only catalog metadata with search and versioned provenance.

- Formatter modules provide defaults for package and command configuration.
- Each module tracks a maintainer and default settings.
- Visual: catalog search; maintainer metadata; enable state across config.

## Editor representation notes
- Render treefmt config as a formatter list with include and exclude filters rather than a raw attribute set.
- Show which formatter claims which files and flag overlapping or unmatched file patterns.
- Generate flake `formatter` and `checks` wiring from config context when editing a flake.
- Keep custom formatter entries in an advanced raw form.
