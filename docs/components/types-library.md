# Module Option Types (`lib.types`)

Scope: Nixpkgs library types used for module options and repository-provided extension types. Source: Nixpkgs `lib.types` library; availability and exact set depend on the pinned Nixpkgs version.

## Core scalar types

- `types.str`: string; merging requires equality unless a custom merge applies.
  > v1: Leaf field panel value row with scalar text editor and equality merge hint.
  > v2: `types.str` is a versioned schema entry used to choose a scalar text field with equality merge hints.
- `types.nonEmptyStr`: non-empty string.
  > v1: Leaf field panel text field with non-empty validation.
  > v2: `types.nonEmptyStr` is a schema entry for a scalar text field with non-empty validation.
- `types.int`: signed integer.
  > v1: Leaf field panel numeric field for signed integers.
  > v2: `types.int` is a schema entry for a numeric field for signed integers.
- `types.bool`: boolean.
  > v1: Leaf field panel boolean toggle.
  > v2: `types.bool` is a schema entry for a boolean field.
- `types.float`: floating point number.
  > v1: Leaf field panel numeric field for floating point values.
  > v2: `types.float` is a schema entry for a numeric field for floating point values.
- `types.number`: number.
  > v1: Leaf field panel numeric field accepting int or float.
  > v2: `types.number` is a schema entry for a numeric field accepting int or float.
- `types.path`: filesystem path.
  > v1: Leaf field panel path field with file drop and path search support.
  > v2: `types.path` is a schema entry for a path field with file picker and drop support.
- `types.port`: valid port number.
  > v1: Leaf field panel numeric field with port range validation.
  > v2: `types.port` is a schema entry for a numeric field with port range validation.
- `types.strMatching regex`: string matching a regular expression.
  > v1: Leaf field panel text field with regex pattern hint and validation.
  > v2: `types.strMatching` is a schema entry for a text field with regex validation.
- `types.lines`: multiline string whose definitions concatenate with newlines.
  > v1: Leaf field panel multiline text field with newline merge behavior.
  > v2: `types.lines` is a schema entry for a multiline text field with newline merge behavior.
- `types.separatedString separator`: string merged with a separator.
  > v1: Leaf field panel text field with semantic separator merge hint.
  > v2: `types.separatedString` is a schema entry for a text field with separator merge metadata.
- Visual: scalar form controls with validation; string pattern hints; port range validation.

## Numeric refinements

- `types.ints.positive`: positive integer.
  > v1: Leaf field panel numeric field constrained to positive integers.
  > v2: `types.ints.positive` is a pinned Nixpkgs schema entry for a positive integer field.
- `types.ints.unsigned`: non-negative integer.
  > v1: Leaf field panel numeric field constrained to non-negative integers.
  > v2: `types.ints.unsigned` is a pinned Nixpkgs schema entry for a non-negative integer field.
- `types.ints.between min max`: integer range.
  > v1: Leaf field panel numeric field with min and max metadata.
  > v2: `types.ints.between` is a pinned Nixpkgs schema entry with min and max metadata.
- `types.ints.above n`, `types.ints.below n`: bound constraints.
  > v1: Leaf field panel numeric field with displayed bound constraints.
  > v2: `types.ints.above` and `types.ints.below` are pinned Nixpkgs schema entries with bound metadata.
- `types.ints.u8`, `u16`, `u32`, `u64` and signed counterparts where provided: fixed-width integer constraints.
  > v1: Leaf field panel numeric field with fixed-width range metadata.
  > v2: Fixed-width integer entries are pinned Nixpkgs schema data verified against the pinned library version, not hardcoded assumptions.
- Visual: numeric input with min, max, and step; bound values displayed from type metadata.

## Composite types

- `types.listOf elemType`: list of elements of a type.
  > v1: Leaf field panel list row with typed element field panels.
  > v2: `types.listOf` is a schema entry for a list field or node with typed element metadata.
- `types.nonEmptyListOf elemType`: non-empty list.
  > v1: Leaf field panel list row with typed elements and non-empty validation.
  > v2: `types.nonEmptyListOf` is a schema entry for a list field or node with non-empty validation.
- `types.attrsOf elemType`: attribute set of values of a type.
  > v1: Containment container or field table with typed value rows keyed by attribute name.
  > v2: `types.attrsOf` supplies element schema metadata, and type metadata does not decide syntactic containment.
- `types.lazyAttrsOf elemType`: lazily evaluated attribute set of values.
  > v1: Containment container with typed lazy value rows.
  > v2: `types.lazyAttrsOf` is a schema entry for lazily evaluated values, and type metadata does not decide syntactic containment.
- `types.nonEmptyAttrs`: non-empty attribute set.
  > v1: Containment container with non-empty validation state.
  > v2: `types.nonEmptyAttrs` is nonstandard and must be marked or removed against the pinned Nixpkgs version.
- `types.attrs`: untyped attribute set; prefer `attrsOf` when element type is known.
  > v1: Containment container with generic expression rows.
  > v2: `types.attrs` is an unvalidated schema entry, and type metadata does not decide syntactic containment.
- `types.list`: untyped list; prefer `listOf` when element type is known.
  > v1: Leaf field panel list row with generic expression elements.
  > v2: `types.list` is a schema entry for a generic list field or node with expression elements.
- `types.submodule`: embedded module option set; accepts module or module path.
  > v1: Inline nested containment container or module view inside the option field panel.
  > v2: `types.submodule` is a schema entry whose literal nested module remains a container or inline module view.
- `types.submoduleWith`: submodule with extra module arguments and specialArgs.
  > v1: Inline nested module view with extra argument scope entries.
  > v2: `types.submoduleWith` is a schema entry with extra module-argument scope entries.
- Visual: recursive type builder; add element type; attribute set row editor; inline submodule form; validation preview.

## Choice and union types

- `types.enum values`: value must be one of a fixed list.
  > v1: Leaf field panel search field restricted to the enum choices.
  > v2: `types.enum` is a closed-choice schema entry, with search offered only when the known values are available.
- `types.either left right`: value matches one of two types.
  > v1: Leaf field panel with a branch selector and typed field panels.
  > v2: `types.either` is a schema entry offering a branch selector with typed value rows.
- `types.oneOf [ types ]`: value matches one of a list of types.
  > v1: Leaf field panel with a type branch selector.
  > v2: `types.oneOf` is a schema entry offering a type branch selector.
- `types.nullOr type`: value is `null` or the given type.
  > v1: Leaf field panel with a null toggle and typed value field.
  > v2: `types.nullOr` is a schema entry with a null toggle and typed value field.
- Visual: dropdown for `enum`; discriminated editor for `either` and `oneOf`; null toggle for `nullOr`.

## Function and package types

- `types.functionTo returnType`: function accepting any argument and returning a value of a type.
  > v1: Expression graph function node showing a return type hint.
  > v2: `types.functionTo` is a schema entry adding a return-type hint to expression function nodes.
- `types.package`: derivation or path-like package value.
  > v1: Leaf field panel package search field with derivation preview.
  > v2: `types.package` is a schema entry for an expression reference with optional catalog selection and preview.
- `types.shellPackage`: package usable as a development shell.
  > v1: Leaf field panel package search field filtered to shell packages.
  > v2: `types.shellPackage` is a schema entry for optional package selection filtered by versioned catalog data.
- `types.drv`: derivation value.
  > v1: Leaf field panel package search field showing derivation preview.
  > v2: `types.drv` is nonstandard and must be marked or removed against the pinned Nixpkgs version.
- `types.pathInStore`: store path.
  > v1: Leaf field panel path field with store path validation.
  > v2: `types.pathInStore` is a schema entry for a path field with store path validation.
- Visual: package picker with derivation preview; function type shows return type only.

## Wrapping and validation

- `types.addCheck type predicate`: apply additional predicate validation after type check.
  > v1: Leaf field panel validation badge with custom predicate message.
  > v2: `types.addCheck` is a predicate-only validation wrapper with optional derived validation feedback.
- `types.coercedTo fromType convert toType`: accept a source type and coerce to target type.
  > v1: Leaf field panel showing source type input and target coercion preview.
  > v2: `types.coercedTo` is a schema entry whose source input and coercion preview are optional derived data.
- `types.unique { message; } type`: enforce uniqueness across merged definitions.
  > v1: Semantic enrichment shows a uniqueness conflict warning on merged definitions.
  > v2: `types.unique` is a merge constraint whose violation is a project semantic merge error, not an inline field warning.
- `types.uniq type`: deprecated uniqueness helper; prefer `unique` where available.
  > v1: Semantic enrichment shows the deprecated uniqueness warning and conflict state.
  > v2: `types.uniq` is a deprecated merge constraint whose violation is a project semantic error with deprecation metadata.
- `types.raw`, `types.anything`, `types.unspecified`: open or unvalidated types with different documentation and merge treatments.
  > v1: Leaf field panel with raw source fallback for open or unvalidated values.
  > v2: Open or unvalidated types are versioned schema entries whose fields use raw expression fallback.
- Visual: validation badge with custom check message; coercion preview; uniqueness conflict warning.

## Merge behavior

- Each type supplies a merge function and a check function.
  > v1: Type schema metadata attached to leaf field panels as validation and merge hints.
  > v2: Merge and check functions are versioned schema metadata attached to fields, and type metadata does not decide syntactic containment.
- Equal values usually merge; lists often concatenate; attribute sets often merge recursively; type mismatches produce definition errors.
  > v1: Semantic enrichment lists definition contributions and conflicts on the field panel.
  > v2: Definition contributions and conflicts are shown in the project semantic view, not on per-file leaf panels.
- `mkIf`, `mkDefault`, `mkForce`, and override priorities interact with merging.
  > v1: Expression graph wrapper nodes and priority chips show merge overrides.
  > v2: `mkIf`, `mkDefault`, `mkForce`, and override priorities are expression wrapper nodes with optional semantic priority metadata.
- Visual: definition contribution list per option; merge operator per type displayed; conflict location list; winner selection under priority.

## Editor representation notes
- Map each type to a primary widget and a type inspector.
- Show the full type expression as a readable label and as an editable type tree.
- Display default, example, and description next to generated widgets.
- Indicate whether a type comes from nixpkgs `lib.types` or from a library extension.
