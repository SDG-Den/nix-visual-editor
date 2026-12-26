# Coercion, String Context, and Special Attributes

Scope: implicit coercion rules, `__toString`, `outPath`, `__functor`, and string context behavior. Source: Nix 2.36 Reference Manual, "String interpolation", "String context", "Attribute set", "Operators".

## Coercion to string

### Interpolation coercion

> v1: interpolation expression node with coercion badge and resolved value preview.

> v2: Interpolation coercion is evaluation-dependent, and its coercion results and previews are optional derived data with provenance and state.

- Trigger: an expression inside `${ }` in a string, path, or attribute name.
- Allowed values:
  - string: interpolates to itself.
    > v1: interpolation node accepts string leaf field value with inline preview.
    > v2: String interpolation accepts a literal string value, with an optional derived preview with provenance and state.
  - path: copied to the Nix store; result is the store path string.
    > v1: path reference node in interpolation with store-copy warning badge.
    > v2: A path in an interpolation slot is copied to the store during evaluation, producing optional derived data with state.
  - derivation: result is the store path of the first output.
    > v1: derivation reference node resolves to first output store path preview.
    > v2: A derivation reference in an interpolation slot resolves to an optional derived first-output store path with state.
  - attribute set with `__toString`: result is `__toString self`.
    > v1: attribute set reference resolves via __toString expression node.
    > v2: An attribute set with `__toString` resolves through that call node, with an optional derived result and state.
  - attribute set with `outPath`: result is the `outPath` string.
    > v1: attribute set reference resolves via outPath expression node.
    > v2: An attribute set with `outPath` coerces through that attribute value, with an optional derived result and state.
- Precedence: when both `__toString` and `outPath` exist, `__toString` wins.
- Failure: attribute set without either attribute throws a coercion error.
- Visual: coercion badge on slot; resolution preview showing which rule applies; store-copy warning for paths.

### Explicit string conversion

> v1: expression graph conversion call node with coercion preview badge.

> v2: Explicit string conversion calls are builtin call nodes, and their coercion results are evaluation-dependent derived data with state.

- `builtins.toString` converts values to strings.
  > v1: expression graph call node with input type and string result preview.
  > v2: `toString` is a builtin call node with a static signature and an optional derived coercion result with state.
- `builtins.toPath` converts a string to a path and is legacy.
  > v1: legacy expression graph call node with string-to-path coercion warning.
  > v2: `toPath` is a legacy builtin call node with an optional derived coercion result and state.
- `builtins.toJSON`, `builtins.toXML`, `builtins.toTOML` equivalent representations handled by their own builtins.
  > v1: expression graph call nodes with structured representation editors and output previews.
  > v2: Each conversion is a builtin call node with catalog metadata where available and an optional derived representation result with state.
- Visual: conversion node with input type and output preview.

### String concatenation coercion

> v1: plus operator node with operand coercion annotations and result preview.

> v2: String concatenation coercion is evaluation-dependent, and its operand coercion results are optional derived data with state.

- `string + value` coerces or rejects according to the same string coercion rules for interpolated values in common cases.
  > v1: expression graph operator node with coercion badge on the second operand.
  > v2: The `+` operator is an operator node whose string coercion result is evaluation-dependent derived data with state.
- `string + path` copies the path into the store and produces a string.
  > v1: expression graph operator node with store-copy warning on the path operand.
  > v2: The `+` operator is an operator node whose path coercion copies to the store and yields optional derived data with state.
- `path + string` produces a path and requires the string to have no store-path context.
  > v1: expression graph operator node with context-free string constraint marker.
  > v2: The `+` operator is an operator node whose path-plus-string constraint is evaluation-dependent with error state.
- Visual: operand coercion annotations on `+`.

## Special attribute protocols

### `__toString`

> v1: special protocol enrichment marking the attribute set node with a coercion badge.

> v2: `__toString` is a special attribute protocol on attrset syntax, and its coercion behavior and results are optional derived data with state.

- Form: `{ __toString = self: string; }`.
- Semantics: called with the set itself; must return a string; used by interpolation and string coercion.
- Visual: protocol badge; self parameter marked as automatic.

### `outPath`

> v1: path-like attribute enrichment marking the set node with store path preview.

> v2: `outPath` is a special attribute protocol on attrset syntax, and path-like coercion behavior and results are optional derived data with state.

- Form: `{ outPath = string; }`; derivations expose it.
- Semantics: fallback string coercion; also used to treat sets as path-like by `import` and similar funcs.
- Visual: path-like set badge; store path preview.

### `__functor`

> v1: callable-set enrichment recognizing functor application edges.

> v2: `__functor` is a callable-set protocol recognized as a self-reference and call edge, not a fixed point.

- Form: `{ __functor = self: arg: result; }`.
- Semantics: allows `set arg`, desugaring to `set.__functor set arg`.
- Interaction: callable sets can contain other attributes and be updated with `//`.
- Visual: callable-set badge; application node recognizes functor protocol.

### Derivation coercion

> v1: derivation reference node with output selector and default-output indicator.

> v2: Derivation coercion resolves to an optional derived output store path with provenance and state.

- Derivation attribute sets coerce to their first output store path or a selected output.
  > v1: output selector search field attached to the derivation reference node.
  > v2: The output selector field contributes to an optional derived output store path with state.
- Visual: output selector on derivation reference; default-output indicator.

## String context

### Context model

> v1: context inspector panel on string-valued expression nodes with context chips.

> v2: String context is evaluation-dependent optional derived data, never guaranteed static metadata.

- A string value is a character sequence plus a set of context elements.
- Context elements reference constant store paths, derivation outputs, or derivation-deep dependencies.
- Context is attached through interpolation, concatenation, and store path operations.
- Visual: context inspector panel per string-valued expression; chips for store paths, outputs, and deep derivations.

### Context inspection builtins

> v1: context inspector panel and expression graph call nodes for context operations.

> v2: Context inspection builtins are call nodes whose results are evaluation-dependent derived data with provenance and state.

- `builtins.hasContext s`: true when context is non-empty.
  > v1: expression graph call node with boolean context presence preview.
  > v2: `hasContext` is a builtin call node whose boolean context result is evaluation-dependent derived data with state.
- `builtins.getContext s`: returns attribute set describing context elements.
  > v1: expression graph call node with structured context attrset preview.
  > v2: `getContext` is a builtin call node whose context attrset result is evaluation-dependent derived data with state.
- `builtins.appendContext s context`: add explicit context elements.
  > v1: expression graph call node with context chip list input.
  > v2: `appendContext` is a builtin call node that takes a context map, with an optional derived result and state.
- `builtins.addDrvOutputDependencies s`: convert constant derivation element to derivation-deep.
  > v1: expression graph call node converting context chip to deep dependency marker.
  > v2: `addDrvOutputDependencies` is a builtin call node transforming evaluation-dependent string context, with optional derived state.
- `builtins.unsafeDiscardStringContext s`: return string with empty context.
  > v1: expression graph call node with discard context warning.
  > v2: `unsafeDiscardStringContext` is a builtin call node with an evaluation-dependent context result and discard warning state.
- `builtins.unsafeDiscardOutputDependency s`: remove output dependency marker.
  > v1: expression graph call node with remove dependency warning.
  > v2: `unsafeDiscardOutputDependency` is a builtin call node with an evaluation-dependent context result and warning state.
- Visual: context operations shown as transformations on the context chip list; warning on discard operations.

### Context constraints

> v1: context-required and context-forbidden markers on affected operator and builtin nodes.

> v2: Context constraints are evaluation-dependent derived checks, never guaranteed static metadata.

- Operations requiring plain strings reject non-empty context, for example path-plus-string concatenation.
  > v1: context-forbidden marker on the operator node with inline error explanation.
  > v2: The path-plus-string constraint is an evaluation-dependent derived check with error state.
- `builtins.toFile` uses string context to determine store dependencies.
  > v1: context-required marker on the call node with dependency edge preview.
  > v2: `toFile` derives store dependencies from evaluation-dependent string context with provenance and state.
- Visual: context-required or context-forbidden markers on operator and builtin arguments; inline error explanation.

## Editor representation notes
- Show coercion results inline without evaluating the full expression.
- Distinguish value preview from store path preview.
- Warn before edits that would copy large paths into the store or discard context.
- Make special attributes discoverable via completion inside attribute sets.
