# Literals and Value Types

Scope: primitive literal forms and the value type universe. Source: Nix 2.36 Reference Manual, "Data Types", "Language Constructs".

## Value types

Every Nix value has one of these types:

| Type | Meaning | Visual hint |
|------|---------|-------------|
| integer | signed 64-bit integer | `int` badge, numeric editor |
| float | 64-bit IEEE 754 float | `float` badge, numeric editor |
| boolean | `true` or `false` | toggle or boolean pill |
| string | byte sequence plus string context | string node with segments |
| path | canonical POSIX path starting with `/` | path chip with target |
| null | single null value | null glyph, optional slot |
| attribute set | name to value mapping | key/value table |
| list | ordered value sequence | ordered list container |
| function | lambda or builtin callable | lambda node or callable badge |
| external | opaque plugin-created value | opaque value badge |

> v1: integer: Numeric leaf field panel with integer range validation.
> v1: float: Numeric leaf field panel with float badge and preview.
> v1: boolean: Boolean leaf field panel rendered as a toggle.
> v1: string: Leaf field panel with a string node, quoting selector, and interpolation slots.
> v1: path: Leaf field panel or expression node with path chip and file drop target.
> v1: null: Null leaf field panel slot, distinct from a missing field.
> v1: attribute set: Containment container, or leaf field panel when its direct values are not literal attrsets.
> v1: list: Expression graph list node, or list connector when elements are literal attrsets.
> v1: function: Expression graph function node with parameter slots and body.
> v1: external: Expression graph node with opaque badge and raw text fallback.

> v2: integer: Expression graph literal node in expression positions and typed scalar field widget in leaf panels, derived from syntax.
> v2: float: Expression graph literal node in expression positions and typed scalar field widget in leaf panels, derived from syntax.
> v2: boolean: Expression graph literal node in expression positions and toggle field widget in leaf panels, becoming a reference when shadowed.
> v2: string: Expression graph literal node in expression positions and string field widget in leaf panels, with interpolation slots and optional context data.
> v2: path: Expression graph literal node in expression positions and path field widget in leaf panels, with a static target preview.
> v2: null: Expression graph literal node in expression positions and null field widget in leaf panels, becoming a reference when shadowed.
> v2: attribute set: Source container that may earn a leaf panel, while virtual attrpath containers participate in leaf detection.
> v2: list: Expression graph node with semantic order, and literal attrset elements attach as child containers or list connectors.
> v2: function: Expression graph function node with syntax-derived parameter rows for identifier, set pattern, defaults, ellipsis, and `@` binding.
> v2: external: Derived or external object with provenance and state, shown read-only with raw source fallback.

## Literal forms

### Integer literal

> v1: Expression graph or leaf field numeric node with 64-bit integer range validation.

> v2: Integer literal is an expression graph literal node in expression positions and an integer field widget in leaf panels, with range validation from syntax.

- Form: decimal digits, non-negative.
- Semantics: signed 64-bit two's complement range, min `-9223372036854775808` through max `9223372036854775807`.
- Note: negative integers are parsed as unary negation of a positive literal, so the minimum integer cannot be written as one positive literal.
- Visual: numeric node with integer constraint; overflow indicator on out-of-range input; negative value renders as unary negation node.

### Float literal

> v1: Expression graph or leaf field numeric node with float badge and precision preview.

> v2: Float literal is an expression graph literal node in expression positions and a float field widget in leaf panels, with optional derived preview states.

- Forms: decimal like `123.43`, fractional without leading zero like `.27`, scientific like `.27e13`.
- Semantics: IEEE 754 double precision.
- Visual: numeric node with float badge; precision indicator; mixed arithmetic result preview shows `float`.

### Boolean literal

> v1: Leaf field panel toggle, or reference node when shadowed.

> v2: Boolean literal is an expression graph literal node in expression positions and a toggle field widget in leaf panels, and a shadowed name is a reference node.

- Forms: `true`, `false`.
- Note: `true` and `false` are also `builtins` attributes; the names are not special and can be shadowed.
- Visual: boolean toggle; if shadowed by a local binding, render as identifier reference instead of literal.

### Null literal

> v1: Leaf field panel null slot, or reference node when shadowed.

> v2: Null literal is an expression graph literal node in expression positions and a null field widget in leaf panels, and a shadowed name is a reference node.

- Form: `null`.
- Note: also `builtins.null`; can be shadowed.
- Uses: optional attribute selection fallback, omitted dynamic attribute keys, optional option values.
- Visual: null glyph; when shadowed render as identifier; distinct from missing value.

### String literal

> v1: Expression graph or leaf field string node with segments, quoting style, and interpolation slots.

> v2: String literal is an expression graph literal node in expression positions and a string field widget in leaf panels, with interpolation slots that can hold expressions or container references.

- Forms: double-quoted string, indented string, unquoted URI.
- Cross-reference: `strings-and-interpolation.md`.
- Visual: string node; quoting style selector.

### Path literal

> v1: Expression graph or leaf field path chip with base resolution and file drop target.

> v2: Path literal is an expression graph literal node in expression positions and a path field widget in leaf panels, with static base resolution and a file drop target.

- Forms: relative, absolute, home-relative, lookup path.
- Cross-reference: `paths-and-lookup.md`.
- Visual: path chip with base resolution and open-file affordance.

### List literal

> v1: Expression graph list node with element slots, or list connector for literal attrset elements.

> v2: List literal is an expression graph list node with semantic order, and literal attrset elements attach as child containers or list connectors.

- Form: `[ element ... ]`.
- Cross-reference: `collections.md`.
- Visual: ordered container with element slots.

### Attribute set literal

> v1: Containment container with child rows, or leaf field panel when its direct values are not literal attrsets.

> v2: Literal attrset is a source container wherever it appears, becomes a leaf panel when it has no child container, and may contain virtual attrpath containers.

- Form: `{ name = expression; ... }`.
- Cross-reference: `collections.md`.
- Visual: key/value table.

### Function literal

> v1: Expression graph function node with parameter slots and body.

> v2: Function literal is an expression graph function node with syntax-derived parameter rows for identifier, set pattern, defaults, ellipsis, and `@` binding.

- Form: `pattern: expression`.
- Cross-reference: `functions.md`.
- Visual: function node with parameter header and body.

### URI literal

> v1: Expression graph or leaf field string node with URI badge and quote action.

> v2: URI literal is an expression graph literal node in expression positions and a string field widget in leaf panels, with quoting as an explicit action.

- Form: unquoted RFC 2396 URI such as `http://example.org/foo.tar.bz2`.
- Semantics: enters the string type.
- Visual: string node with URI badge; quoting action available.

### External value

> v1: Expression graph node with opaque badge and raw text fallback, not directly editable.

> v2: External value has no source anchor, carries provenance and state, and renders read-only with raw source fallback.

- Created only by Nix plugins; can be substituted into expressions but not constructed or inspected by Nix code.
- Visual: opaque badge; no inline value editing.

## Editor representation notes
- Literal nodes carry an inferred type badge.
- Keep string and path values distinct even when the text is identical.
- Literal keyword recognition (`true`, `false`, `null`) must respect local shadowing.
- Integer input validation must account for unary negation and 64-bit bounds.
