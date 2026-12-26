# Strings and String Interpolation

Scope: all string literal forms, escaping, and `${ }` interpolation. Source: Nix 2.36 Reference Manual, "String literals", "String interpolation", "String context".

## String literal forms

### Double-quoted string

> v1: Expression graph or leaf field string node with literal segments, escape text, interpolation slots, and preserved quote style.

> v2: Double-quoted string is an expression graph literal node in expression positions and a string field widget in leaf panels, with preserved quoting style and interpolation slots.

- Form: text enclosed in `"` pairs; can span multiple lines.
- Escapes required: `\"`, `\\`, `\${`.
- Escapes available: `\n`, `\r`, `\t`; `\` escapes any following character.
- `$${` is written literally and does not open interpolation.
- Visual: string node with alternating literal-text segments and interpolation slots.

### Indented string

> v1: Expression graph or leaf field indented string node with dedent preview and preserved indentation.

> v2: Indented string is an expression graph literal node in expression positions and a string field widget in leaf panels, with dedent preview as derived data and source bytes preserved.

- Form: text enclosed in `''` pairs.
- Dedent: strips from each line the minimal common leading indentation, ignoring empty lines.
- Opening newline: whitespace and newline after the opening `''` are ignored when the first line has no non-whitespace text.
- Tabs are not stripped.
- Escapes: `''$` yields `$`; `'''` yields `''`; `''\n`, `''\r`, `''\t`; `''\` followed by any character escapes that character; `''${` yields literal `${`.
- `$${` is written literally.
- Visual: indented string node with dedent preview, gutter alignment, and inserted indentation shown as editor-only.

### URI literal

> v1: Expression graph or leaf field string node with URI badge and preserved unquoted form.

> v2: URI literal is an expression graph literal node in expression positions and a string field widget in leaf panels, with preserved unquoted source form.

- Form: unquoted RFC 2396 URI.
- Semantics: string value.
- Visual: string node with URI badge.

## Interpolation

### Interpolation element

> v1: Interpolation container slot in a string or path node holding a child expression graph node.

> v2: Interpolation slots are source expression positions that can hold expression nodes or container references, and an empty slot shows an error state.

- Form: `${` expression `}` inside a string, path, or attribute name.
- Nesting: interpolated expressions may contain nested strings and interpolations.
- Visual: interpolation container node with expression child slot; empty slot shows error marker.

### Interpolated value coercion

> v1: Coercion badge and semantic type preview on the interpolation slot, with raw text fallback.

> v2: Coercion feedback on interpolation slots is optional derived information with loading, ready, partial, stale, unavailable, and error states, never assumed static.

- Allowed interpolated values: string, path, or attribute set with `__toString` or `outPath`.
- Path: copied to the Nix store; result is the store path string.
- Derivation: interpolates to its first output's store path.
- Attribute set: `__toString` function result, else `outPath`, else error.
- Flake inputs: expose `outPath`, so they interpolate.
- Visual: coercion badge on interpolation slot; preview of resolved value type; warning when a path will be copied into the store.

### Attribute name interpolation

> v1: Dynamic key row or label in a containment container with an expression slot and null-omit indicator.

> v2: Attribute name interpolation in key position is a dynamic key row with an expression slot, while dynamic selection such as `set.${name}` is an expression graph selection segment, not a key row.

- Form: `{ ${name} = value; }` and `set.${name}`.
- Dynamic attribute key evaluating to `null` omits the attribute in a set literal.
- Visual: dynamic key badge; null-omit indicator on attribute set rows.

### Path interpolation

> v1: Path chip in the expression graph or leaf field with embedded interpolation slots.

> v2: Path literal with interpolation slots is an expression graph node or leaf field widget whose slots can hold expression nodes or container references, with static slash-prefix validation.

- Form: `./${foo}-${bar}.nix`.
- Rule: at least one slash must appear before any interpolated expression for the path to be recognized.
- Visual: path node with embedded interpolation slots; slash-prefix validation.

## String context

> v1: String nodes carry a context inspector chip from optional semantic enrichment while the literal text stays canonical source.

> v2: String context is optional derived information with provenance and states, while the literal text remains canonical source and context controls appear in the inspector.

- Every string value carries a set of context elements that track referenced store paths and outputs.
- Created by interpolation, string concatenation, and store path helpers.
- Inspect and manipulate via `builtins.getContext`, `builtins.hasContext`, `builtins.appendContext`, `builtins.unsafeDiscardStringContext`.
- Detailed model: `coercion-and-context.md`.
- Visual: context inspector chip showing referenced store paths and outputs; warning icon when context is non-empty.

## Editor representation notes
- String node segments: literal text, escape sequence, interpolation slot, protected literal `${`.
- Quoting style switch must re-escape content correctly between double-quoted and indented forms.
- Show live dedent preview for indented strings.
- Interpolation slots accept any expression; type and coercion diagnostics appear inline.
- Never render literal `${` as an interpolation slot.
