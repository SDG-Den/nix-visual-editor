# Lists and Attribute Sets

Scope: list literals, attribute set literals, recursive sets, inherit, selection, update, and callable sets. Source: Nix 2.36 Reference Manual, "List literal", "Attribute set", "Recursive sets", "Inheriting attributes", "Operators".

## Lists

### List literal

> v1: expression graph list node with ordered element slots and a list connector for attrset elements.

> v2: expression graph list node with ordered elements and child containers for literal attrset elements.

- Form: `[ element ... ]`; whitespace-separated; empty list is `[]`.
- Strictness: strict in length, lazy in element values.
- Parentheses: function applications and other compound elements must be parenthesized, for example `[ (f 1) { a = 1; } ]`.
- Visual: ordered list container with element slots, add/remove/reorder controls, parenthesis hints for call elements.

### List element access

> v1: expression graph call nodes with index annotations on list slots when semantic enrichment recognizes access.

> v2: expression graph call nodes for builtin access with signatures from static builtin metadata.

- Builtin access: `builtins.elemAt`, `builtins.head`, `builtins.tail`, `builtins.length`, `builtins.elem`.
- Visual: index annotations on list slots when used by simple access patterns.

## Attribute sets

### Attribute set literal

> v1: containment container in the containment flowchart or tree.

> v2: structural container for literal attrset syntax wherever it appears, with binding rows.

- Form: `{ name = expression; ... }`; empty set is `{}`.
- Rules: attributes may appear in any order; each name may occur only once; every value expression ends with `;`.
- Visual: key/value table with row reorder, duplicate-key error, and inline value slots.

### Attribute path assignment

> v1: virtual containment container built from attribute path prefixes, preserving original syntax.

> v2: virtual container built from attribute path prefixes that participates in leaf detection and preserves flat source syntax.

- Form: `{ a.b.c = 1; }`.
- Semantics: expands to nested attribute sets.
- Visual: flat key row with expand/collapse into nested table; conflict detection for overlapping assignments.

### Attribute name forms

> v1: attribute rows with key-type badges, a dynamic name expression node, and a null-omit marker.

> v2: attribute rows with distinct key forms, where dynamic keys are dynamic key rows with expression slots and null omission.

- Identifier: `foo = 1;`.
- String literal: `"foo bar" = 1;`.
- Dynamic: `${expr} = 1;`, must evaluate to a string or `null`; `null` omits the attribute.
- Visual: distinct key-type badges; dynamic key expression slot; null-omit indicator.

### Recursive attribute set

> v1: containment container with a binding scope node and fixed-point reference links for recursive names.

> v2: recursive container modifier with scope links between rows and fixed-point semantics, with cycles neutral unless evaluation reports an error.

- Form: `rec { name = expression; ... }`.
- Semantics: attribute names are in scope for all attribute values; infinite recursion is possible; names do not leak to the enclosing scope.
- Visual: `rec` badge; scope links between sibling attributes; cycle warning; enclosing-scope boundary marker.

### Inherit

> v1: explicit inherit rows in the container or let block, plus reference edges to resolved bindings.

> v2: inherit rows in the container or let block with static scope links to resolved bindings.

- Forms: `inherit a b;` and `inherit (source) a b;`.
- Allowed in attribute sets and `let` expressions.
- Desugaring: `a = a;` and `a = source.a;`.
- Visual: inherit node listing names, optional source expression slot, resolved binding links.

### Attribute selection

> v1: expression graph selection node with reference edges and an optional fallback child.

> v2: expression graph selection node with selection segments, optional fallback, and static scope links.

- Forms: `set.attr`, `set.a.b`, `set.${name}`, `set.a or fallback`.
- Semantics: missing attribute without `or` aborts evaluation; `or` evaluates the fallback.
- Visual: selection chain with attribute segments, optional fallback slot, missing-attribute warning, dynamic segment badge.

### Has-attribute test

> v1: expression graph operator node with an attrpath picker field.

> v2: expression graph operator node for the has-attribute test with an attrpath picker field.

- Form: `set ? attrpath`.
- Semantics: boolean; nested attrpath returns `false` when an intermediate attribute is missing.
- Visual: predicate node with attrpath picker and result preview.

### Attribute update

> v1: expression graph merge node highlighting right-biased keys with semantic enrichment.

> v2: expression graph operator node for shallow right-biased merge without evaluation-derived highlighting.

- Form: `set1 // set2`.
- Semantics: shallow merge; right side wins on duplicate keys; strict in both sets to weak head normal form; not recursive.
- Visual: merge node highlighting right-biased keys; shallow-merge warning; expanded result preview.

### Callable attribute set

> v1: containment container marked callable, with a fixed-point reference link from the `__functor` field.

> v2: container with a callable marker and a `__functor` callable self-reference and call edge, not a fixed point.

- Form: attribute set with `__functor = self: arg: ...;`.
- Semantics: `set arg` invokes `set.__functor set arg`.
- Visual: callable-set badge; functor attribute marked as call protocol.
- Cross-reference: `coercion-and-context.md`.

## Related builtins
- `builtins.attrNames`, `builtins.attrValues`, `builtins.getAttr`, `builtins.hasAttr`, `builtins.removeAttrs`, `builtins.listToAttrs`, `builtins.mapAttrs`, `builtins.intersectAttrs`, `builtins.zipAttrsWith`, `builtins.catAttrs`, `builtins.concatLists`, `builtins.concatMap`.
  > v1: expression graph call nodes with collection-typed argument slots and semantic enrichment, with a raw text fallback.
  > v2: expression graph call nodes with collection-typed argument slots and builtin signatures from static builtin metadata.
- Visual: call nodes with collection-typed argument slots and doc popovers.

## Editor representation notes
- Attribute ordering in source is semantically irrelevant; keep source order for display and offer sorting as an explicit action.
- Flatten and expand attribute paths without changing semantics.
- Distinguish `rec`, `let`, and plain sets in scope visualization.
- Parenthesize list elements automatically when inserting function applications.
