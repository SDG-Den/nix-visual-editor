# Packages, Derivations, and Overlays (Nixpkgs Layer)

Scope: Nixpkgs package authoring conventions built on top of the Nix language. Source: Nixpkgs manual, "Packages", "Overlays", "Stdenv".

## Package sets

### Nixpkgs package set

> v1: Package attribute set shown as a containment container and search field with system badge.

> v2: `pkgs` is an expression reference to an external package set, not a syntactic container, and package browsing is a read-only semantic view with provenance and state.

- `pkgs`: Nixpkgs package set for a system and configuration.
- Flake access: `inputs.nixpkgs.legacyPackages.<system>` or `import inputs.nixpkgs { system = "..."; }`.
- Configuration inputs: `config` for Nixpkgs config, `overlays` for package set overlays.
- Visual: package browser with attribute paths; `pkgs.<name>` completion; system and config badge.

### Package definition function

> v1: Expression graph function node with argument pins fed by package set scope links.

> v2: Package definition functions are expression function nodes with set-pattern parameters and optional derived callPackage argument links, not lexical module arguments.

- CallPackage-style pattern: `{ lib, stdenv, fetchurl, ... }: stdenv.mkDerivation { ... }`.
- Arguments are injected from the package set; `callPackage` supplies them automatically.
- `...` allows additional package set attributes and avoids breakage.
- Visual: argument list annotated with package set source; missing or unused argument hints; call-site preview.

### `callPackage` and friends

> v1: Expression graph call nodes with package file path and override argument table.

> v2: `callPackage` helpers are expression call nodes with actual file and argument expressions, not editable override panels.

- `callPackage file args`: evaluate a package function with package set arguments plus overrides.
  > v1: Expression graph call node with package file path and override table.
  > v2: `callPackage` is an expression call node with file path and argument expressions.
- `callPackages`: directory of package functions.
  > v1: Expression graph call node with directory package reference.
  > v2: `callPackages` is an expression call node with a directory path expression.
- `callPackageWith`, `makeOverridable`: lower-level helpers.
  > v1: Expression graph helper call nodes with override chain links.
  > v2: `callPackageWith` and `makeOverridable` are expression call nodes with optional derived override chain metadata.
- Result gains `.override` and `.overrideDerivation` helpers where supported.
- Visual: callPackage form with `pkgs`, file path, and override argument table.

## Stdenv derivation

### `stdenv.mkDerivation` attributes

> v1: Leaf field panel grouped into derivation sections with typed field rows and raw fallback.

> v2: `stdenv.mkDerivation` is a call node with a literal attrset argument container, and attribute fields are rows only when that argument is literal.

- Identity: `pname`, `version`, `name`, `src`, `outputs`.
- Sources and patches: `src`, `patches`, `sourceRoot`, `postFetch`, `prePatch`, `postPatch`.
- Dependencies: `buildInputs`, `nativeBuildInputs`, `propagatedBuildInputs`, `propagatedNativeBuildInputs`, `depsBuildBuild`, `depsBuildHost`, `depsHostHost`, `depsTargetTarget`, `checkInputs`.
- Build controls: `strictDeps`, `dontBuild`, `dontInstall`, `dontConfigure`, `dontCheck`, `dontFixup`, `makeFlags`, `cmakeFlags`, `mesonFlags`, `ninjaFlags`.
- Phases: `unpackPhase`, `patchPhase`, `configurePhase`, `buildPhase`, `checkPhase`, `installPhase`, `fixupPhase`, `installCheckPhase`, `distPhase`; `pre<Phase>` and `post<Phase>` hooks.
- Output controls: `outputs`, `separateDebugInfo`, `enableParallelBuilding`, `enableParallelChecking`.
- Metadata: `meta`, `passthru`.
- Structured attrs: `__structuredAttrs`, `env`.
- Visual: grouped derivation form; phase timeline with overridden phases highlighted; dependency split by build, host, target; shell code editors with syntax highlighting.

### `meta` fields

> v1: Leaf field panel with metadata field rows and catalog pickers for license and maintainers.

> v2: Meta fields are rows in a literal `meta` attrset container, and license and maintainer pickers use versioned catalog data.

- Common fields: `description`, `homepage`, `changelog`, `license`, `maintainers`, `mainProgram`, `platforms`, `badPlatforms`, `broken`, `unfree`, `priority`, `position`, `longDescription`.
- Visual: meta form with license and maintainer pickers; platform matrix; unfree and broken badges.

### `passthru`

> v1: Containment container and leaf field panel with reference links to passthru definitions.

> v2: `passthru` is a literal attrset container child with expression field rows and optional static references, not a fixed schema.

- Additional attributes attached to the derivation for downstream consumers, for example tests, plugins, or update scripts.
- Visual: passthru table; references to `passthru` values shown with link to definition.

## Shells and build helpers

### Shells

> v1: Leaf field panel dev shell form with package list rows and shellHook text field.

> v2: `mkShell` and `mkShellNoCC` are expression call nodes whose literal attrset arguments may contain shell attributes, without a fixed shell schema panel.

- `mkShell`, `mkShellNoCC`: development shell derivations.
  > v1: Expression graph call nodes with dev shell field panel preview.
  > v2: `mkShell` and `mkShellNoCC` are expression call nodes with optional literal attrset argument containers.
- Shell attributes include `packages`, `buildInputs`, `nativeBuildInputs`, `shellHook`, `inputsFrom`.
  > v2: Shell attributes are fields of a literal attrset argument when present, not fixed editable panel fields.
- Visual: dev shell form; package list with autocomplete; shellHook editor.

### Script and text builders

> v1: Leaf field panels with builder specific fields and raw text fallback for scripts.

> v2: Write builders are call nodes with their actual positional or attrset arguments, not uniform attrset panels.

- `runCommand`, `runCommandLocal`: derivation whose builder runs a command.
  > v1: Expression graph call node with command text and builder fields.
  > v2: `runCommand` and `runCommandLocal` are call nodes with positional name and script arguments and a literal attrset argument.
- `writeText`, `writeTextFile`, `writeScript`, `writeScriptBin`, `writeShellScript`, `writeShellScriptBin`, `writeShellApplication`: text and script derivations.
  > v1: Leaf field panel per write builder with text content and executable path preview.
  > v2: `writeText` and `writeScript` builders take positional arguments rather than attrset panels, while `writeTextFile` and `writeShellApplication` contain literal attrset argument containers.
- Visual: builder helpers with fields relevant to each helper; executable path preview.

### Composition helpers

> v1: Expression graph composition nodes with output path preview and binary path builder.

> v2: Composition helpers are expression call nodes with optional derived output previews, and the duplicated `buildEnv` entry is a documentation error corrected as one item.

- `symlinkJoin`, `buildEnv`, `linkFarm`, `buildEnv`: compose outputs and environments.
  > v1: Expression graph composition tree node with output path preview.
  > v2: `symlinkJoin`, `buildEnv`, and `linkFarm` are expression call nodes with optional derived output previews, and the duplicate `buildEnv` is corrected.
- `lib.getExe`, `lib.getExe'`, `lib.makeBinPath`: executable and path helpers.
  > v1: Expression graph path helper call nodes with binary path preview.
  > v2: `lib.getExe`, `lib.getExe'`, and `lib.makeBinPath` are expression call nodes with optional derived path previews.
- Visual: composition tree; output path preview; binary path builder.

### Fetch helpers

> v1: Leaf field panel fetcher form with type specific fields and hash input validation.

> v2: Fetchers are expression call nodes with actual arguments and optional versioned schema hints, and update-hash is an external action.

- `fetchurl`, `fetchzip`, `fetchgit`, `fetchFromGitHub`, `fetchFromGitLab`, `fetchFromSourcehut`, `fetchpatch`, `fetchPypi`, `fetchCrate`, `fetchNpmDeps`: common fetchers.
  > v1: Expression graph call node with fetcher picker and type specific fields.
  > v2: Common fetchers are expression call nodes with actual arguments and optional versioned schema metadata.
- Hash attributes: `hash` (SRI or legacy), `sha256` legacy.
  > v2: Hash attributes are expression field rows with format hints, and update-hash is an external action with confirmation and state.
- Visual: fetcher picker with type-specific fields; hash input with format detection; update-hash action hint.

## Overrides

### `.override`

> v1: Expression graph override call node with overridable argument fields and changed dependency preview.

> v2: `.override` is an expression selection and call node targeting a package reference, with argument expressions preserved in source.

- Overrides function arguments of a package produced by `callPackage`.
- Form: `pkg.override { arg = value; }`.
- Visual: override form listing overridable arguments; preview of changed dependency.

### `.overrideAttrs`

> v1: Expression graph override node with diff view and prev reference scope link.

> v2: `.overrideAttrs` is an expression selection and call node whose function argument is an expression node with `prev` as a lexical binding.

- Overrides attributes of the `mkDerivation` call; receives previous attributes and returns updated attributes.
- Form: `pkg.overrideAttrs (prev: { ... })`.
- Visual: diff view of changed derivation attributes; previous value references via `prev`.

### `.overrideDerivation`

> v1: Expression graph advanced override node with warning badge and raw fallback.

> v2: `.overrideDerivation` is an expression selection and call node presented as an advanced action with warning and raw fallback.

- Overrides arguments of the final `derivation` call; lower-level and rarely preferred.
- Visual: advanced override action with warning.

### Override chains

> v1: Expression graph chain nodes showing override layers with reorder controls.

> v2: Override chains are derived semantic views of nested call expressions, and reordering an override chain is a semantic edit requiring dependency validation.

- Multiple overrides can compose; order matters for `overrideAttrs` functions that read `prev`.
- Visual: chain list showing base package and each override layer; final attribute diff; reorder controls.

## Overlays

### Overlay shape

> v1: Expression graph fixed-point function node with final and prev scope links and attrs container.

> v2: An overlay is an expression function node with `final` and `prev` parameters forming a fixed point, and a literal returned attrset is a container child.

- Overlay function: `final: prev: { packageName = ...; }`.
- `final` is the final package set after all overlays; `prev` is the package set before this overlay.
- Attributes added or replaced in the returned set.
- Visual: overlay editor with `final` and `prev` scope badges; package attribute table; recursion indicator for `final` references.

### Overlay composition

> v1: Expression graph overlay stack nodes showing composition order and contribution list.

> v2: Overlay composition order is semantic, and composition helpers are expression call nodes with optional derived stack metadata.

- Overlays apply in list order; later overlays see earlier results through `prev` and all results through `final`.
  > v1: Overlay stack nodes with ordered edges and contribution list.
  > v2: Overlay stack order is semantic and shown as a derived view over the overlay list.
- Composition helpers: `lib.composeExtensions`, `lib.composeManyExtensions`, `lib.fixedPoints.extends`.
  > v1: Expression graph fixed-point composition call nodes with extension chain preview.
  > v2: `lib.composeExtensions`, `lib.composeManyExtensions`, and `lib.fixedPoints.extends` are expression call nodes with optional derived composition previews.
- NixOS option: `nixpkgs.overlays = [ ... ];`.
  > v1: Leaf field panel row linked to the overlay stack view.
  > v2: `nixpkgs.overlays` is a module option definition whose list expression links to the overlay stack derived view.
- Flake output: `overlays.<name>`.
  > v1: File overview and containment row for the named flake overlay output.
  > v2: `overlays.<name>` is a flake output semantic entry linked to its source expression, not a source containment row.
- Visual: overlay stack with order; entry and exit preview; overlay contribution list.

### Package set extension

> v1: Expression graph extension node on the package set container with package diff preview.

> v2: `pkgs.extend` and `pkgs.appendOverlays` are expression call nodes on an external package set reference.

- `pkgs.extend overlay`, `pkgs.appendOverlays [ ... ]`: apply overlays to a package set.
  > v1: Expression graph extension call nodes attached to the package set container.
  > v2: Package set extension calls are expression call nodes with optional derived package diff previews.
- Visual: extension node on package set; resulting package diff preview.

## Editor representation notes
- Recognize `mkDerivation`, `callPackage`, overlays, and fetchers as domain-specific editors within Nix syntax.
- Derive dependency role badges from attribute names and types.
- Show override layers as a stack rather than a single transformed value.
- Keep raw attribute editing available and keep generated previews clearly read-only.
