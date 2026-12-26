# Module System

Scope: the Nix module system used by NixOS, Home Manager, nix-darwin, flake-parts, devenv, wrapper modules, and other tools. Source: Nixpkgs module system conventions and documented option semantics.

## Module shape

### Module value

> v1: Rendered as an expression graph function node or attrs container with module arguments as scope links.

> v2: A module is an attrset module or a set-pattern function module, with module arguments recognized only in known module contexts and kept distinct from lexical scope.

- A module is an attribute set or a function returning an attribute set.
- Function form: `{ config, options, lib, pkgs, ... }: { ... }`.
- Module arguments are passed according to the module function signature, inspected via `builtins.functionArgs`; only explicitly named parameters receive values.
- `args@{ ... }` binds only the named arguments, not the full argument set.
- `...` allows future arguments without breaking the module.
- Visual: module header editor with recognized arguments; unknown argument warning; ellipsis hint.

### Module attributes

> v1: Attrs containers and leaf panels expose imports, options, and config as containment rows.

> v2: `imports` is a module list with file overview inclusion edges, `options` and `config` are source containers or expressions, and `meta`, `_module`, and `disabledModules` are explicit rows or inspector metadata.

- `imports`: list of additional modules or module paths.
- `options`: option declarations.
- `config`: option value definitions.
- `meta`: module metadata where supported by host module system.
  > v2: `meta` is an explicit row or inspector metadata.
- `_module`: internal module system options and arguments.
  > v2: `_module` is an explicit row or inspector metadata.
- `disabledModules`: host-specific option to disable imported modules.
  > v2: `disabledModules` is an explicit row or inspector metadata.
- A module may return nested `imports` and `options` and `config`; top-level definitions may also be written directly as option paths.
- Visual: four-pane structure for header, imports, options, config; direct definitions shown under config.

## Option declarations

### `lib.mkOption`

> v1: Leaf field panel driven by option metadata, with type, default, and description as typed fields.

> v2: `lib.mkOption` is a call node with its actual arguments, not an option value toggle, and option declaration fields are schema metadata.

- Fields: `type`, `default`, `defaultText`, `example`, `description`, `relatedPackages`, `apply`, `internal`, `visible`.
- `type`: a `lib.types` type describing allowed values and merge behavior.
- `default`: default value when no definition exists.
- `defaultText`: display string when default is not directly printable.
- `apply`: transformation applied after merging.
- `internal` and `visible`: hide from docs and option listings.
- Visual: option table row with type picker, default editor, description markdown, example display, and docs preview.

### `lib.mkEnableOption`

> v1: Leaf field panel showing a boolean toggle and companion mkIf link.

> v2: `lib.mkEnableOption` is a call node declaring a boolean option, not a toggle value, with a companion `mkIf` link only when present in source.

- Creates a boolean option with default `false` and generated description.
- Companion pattern: `cfg = config.<path>;` and `lib.mkIf cfg.enable { ... }`.
- Visual: enable toggle generated from the option; auto-generated description shown; companion `mkIf` block link.

### `lib.mkPackageOption`

> v1: Leaf field panel with a package search field and semantic package preview.

> v2: `lib.mkPackageOption` is a call node with its actual arguments and optional catalog metadata for package selection.

- Creates a package-typed option with configurable default and description.
- Visual: package picker with current `pkgs` version preview.

### Option paths

> v1: Nested containment containers mirror the option path with semantic path diagnostics.

> v2: Option paths are source attrpath bindings or virtual containers, and merged path diagnostics belong to the project semantic view.

- Nested attribute sets define option hierarchy, for example `services.nginx.enable`.
- Option declaration and definition paths must refer to the same path.
- Visual: tree view mirroring the option namespace; unknown option path diagnostics.

## Config definitions

### Definition merging

> v1: Semantic enrichment overlays merged definition contributions and conflicts on the option field panel.

> v2: Merged definitions, priorities, contributors, and conflicts live in the project semantic view, not on per-file leaf panels.

- Multiple modules may define the same option; the option type's merge function combines values.
- Lists commonly concatenate; attribute sets merge; some types require unique values; conflict errors appear when no merge rule applies.
- Visual: merged definitions view; per-module contribution list; conflict and merge result preview.

### Conditionals and blocks

> v1: Wrapper nodes in the expression graph show conditions and merge blocks around child containers.

> v2: Conditional and merge helpers are expression wrapper nodes that preserve wrapped syntax, with reorder controls only for explicit list or schema order.

- `lib.mkIf condition value`: conditionally include a definition or block of definitions.
  > v1: lib.mkIf: Expression graph wrapper node with condition pin and wrapped value edge.
  > v2: lib.mkIf: Expression wrapper node with a condition pin and wrapped value edge.
- `lib.mkMerge [ ... ]`: merge a list of definitions or modules; useful for conditional blocks.
  > v1: lib.mkMerge: Expression graph merge wrapper node around a list of child expressions or containers.
  > v2: lib.mkMerge: Expression wrapper node around a list of child expressions or containers.
- `lib.optionals condition list`: conditional list elements.
  > v1: lib.optionals: Expression graph conditional list node with condition pin.
  > v2: lib.optionals: Conditional list expression node with a condition pin.
- `lib.optional condition value`: conditional single-element list.
  > v1: lib.optional: Expression graph conditional value node with condition pin.
  > v2: lib.optional: Conditional single-element list expression node with a condition pin.
- `lib.optionalAttrs condition attrs`: conditional attribute set elements.
  > v1: lib.optionalAttrs: Expression graph wrapper node with condition pin and attrs container child.
  > v2: lib.optionalAttrs: Wrapper node that receives a container child only when its second argument is a literal attrset.
- Visual: conditional wrapper nodes showing condition and branch; merge block nodes with reorder controls; list inclusion toggles.

### Priorities and ordering

> v1: Priority chips and sorted definition stack on the leaf field panel via semantic enrichment.

> v2: Priority and ordering helpers are wrapper nodes with priority or order metadata, while merged priorities and conflicts live in the project semantic view.

- `lib.mkDefault value`: lower-priority definition, default priority 1000 in nixpkgs lib.
  > v1: lib.mkDefault: Expression graph wrapper node annotated with a low-priority chip.
  > v2: lib.mkDefault: Expression wrapper node annotated with low-priority metadata.
- `lib.mkOptionDefault value`: option-default priority 1500.
  > v1: lib.mkOptionDefault: Expression graph wrapper node annotated with an option-default priority chip.
  > v2: lib.mkOptionDefault: Expression wrapper node annotated with option-default priority metadata.
- `lib.mkForce value`: high-priority definition, priority 50.
  > v1: lib.mkForce: Expression graph wrapper node annotated with a force priority chip.
  > v2: lib.mkForce: Expression wrapper node annotated with force priority metadata.
- `lib.mkOverride priority value`: explicit numeric priority.
  > v1: lib.mkOverride: Expression graph wrapper node carrying a numeric priority field.
  > v2: lib.mkOverride: Expression wrapper node carrying a numeric priority expression field.
- `lib.mkOrder priority value`, `lib.mkBefore`, `lib.mkAfter`: ordering for list merge where supported; nixpkgs lib uses 500 for before and 1500 for after.
  > v1: lib.mkOrder, lib.mkBefore, and lib.mkAfter: Expression graph ordering wrapper nodes on list merge entries.
  > v2: lib.mkOrder, lib.mkBefore, and lib.mkAfter: Ordering wrapper nodes on list merge entries with optional priority metadata.
- Numeric priorities are nixpkgs lib conventions; verify against the lib version in use.
- Visual: priority chips on definitions; conflict winner highlight; sorted definition stack.

## Module composition

### `imports`

> v1: File overview and containment links show imported modules and duplicate collapse.

> v2: `imports` is a module list row and file overview module inclusion edge, with duplicate suppression shown in the project semantic view.

- Imports are recursive and deduplicated by module identity in standard module system implementations.
- Imported modules share the same option namespace.
- Visual: module graph; imported file links; duplicate import collapse with note.

### `specialArgs` and `_module.args`

> v1: Module argument scope panel and scope links expose supplied special and module arguments.

> v2: `specialArgs` and `_module.args` are module-argument scope entries, not lexical bindings.

- `specialArgs`: extra arguments supplied at evaluation entry, available to all modules.
  > v1: specialArgs: Scope entries on module function nodes shown in the argument panel.
  > v2: specialArgs: Module-argument scope entries on module function nodes.
- `_module.args`: module arguments defined through the module system with dependency semantics.
  > v1: _module.args: Scope entries with dependency edges shown in the argument panel.
  > v2: _module.args: Module-argument scope entries with dependency edges.
- Visual: argument panel showing supplied special args; usage links from module headers.

### `submodule` and `submoduleWith`

> v1: Nested attrs container and leaf field panel expandable inline in the option value.

> v2: `submodule` and `submoduleWith` are schema types whose nested module values are inline module views or containers with extra argument scope entries.

- Option types that embed a nested module evaluation.
- Common for structured collections of settings, for example service configuration records.
- Visual: nested module editor embedded in an option value; expand into a form or a module view.

### Module reuse and aliases

> v1: Semantic enrichment shows migration banners and reference links from old to new option paths.

> v2: Compatibility helpers follow actual semantics, linking renamed paths, exposing aliases, and showing removed options without a destination path.

- `lib.mkRenamedOptionModule`, `lib.mkRemovedOptionModule`, `lib.mkAliasOptionModule`, `lib.mkAliasDefinitions`: compatibility and alias helpers.
  > v1: Compatibility helpers: Expression graph call nodes with migration banners and option path links.
  > v2: Compatibility helpers: Call nodes modeled by actual semantics, with migration links only where a destination path exists.
- Visual: migration banners; old path to new path links; removal explanation.

## Editor representation notes
- Derive form controls from option declarations and types, not from free-form key/value editing alone.
- Show option metadata: type, default, example, description, declaring module, defining modules.
- Render the module graph and option namespace as linked views.
- Keep raw Nix editing available side by side with structured option editing.
- Do not hide `mkIf`, `mkMerge`, or priority wrappers; visualize them explicitly.
