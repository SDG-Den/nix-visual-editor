# Bindings and Scope

Scope: `let`, legacy `let`, `with`, recursive scopes, inherit placement, and scope extension. Source: Nix 2.36 Reference Manual, "Let-expressions", "With-expressions", "Scoping rules", "Inheriting attributes".

## Binding forms

### Let expression

> v1: expression graph binding scope node with let binding rows and scope/reference links.

> v2: expression graph binding scope node with binding rows, static scope links, and fixed-point semantics.

- Form: `let name = expression; ... in body`.
- Semantics: recursive; every binding is in scope in every binding's expression and in the body; bindings shadow outer definitions.
- Visual: `let` block with binding rows and body slot; scope arrows from references to bindings; shadowing badge.

### Legacy let expression

> v1: expression graph binding scope node marked legacy, with a raw text edit for conversion.

> v2: expression graph binding scope node marked legacy with a raw source conversion action.

- Form: `let { name = expression; ... body = expression; }`.
- Semantics: recursive attribute set form; `body` attribute holds the result.
- Status: documented as older syntax that should not be used in new code.
- Visual: legacy syntax warning with convert-to-modern-let action.

### With expression

> v1: expression graph with scope node linked to an open scope panel for possible names.

> v2: expression graph with open scope node linked to a scope panel with resolved, ambiguous, open-with, and unresolved states.

- Form: `with setExpression; body`.
- Semantics: adds attributes of the set to the lexical scope of `body` as implicit definitions.
- Shadowing: explicit definitions shadow `with` bindings; outer `with` bindings are shadowed by inner `with` bindings.
- Dynamic risk: bindings supplied by `with` are not statically known from the attribute set expression when analysis is shallow.
- Visual: `with` scope panel listing known or possible names; ambiguous-reference warning; conversion hint to explicit attribute selection or `let`.

### Inherit in let

> v1: inherit binding rows in the let scope node with reference links to the source.

> v2: inherit rows in the let binding scope with static scope links to resolved bindings.

- Forms: `inherit x y;`, `inherit (set) a b;`.
- Semantics: adds bindings to the let scope; `inherit (set) a` is equivalent to `a = set.a;`.
- Visual: inherit binding rows with source selector; unresolved name warning.

## Scope model

### Explicit and implicit definitions

> v1: scope/reference links differentiated by explicit or implicit definition source.

> v2: static scope links differentiated by explicit lexical or implicit with definition source.

- Explicit sources: `let`, `rec`, function patterns.
- Implicit source: `with`.
- Replacement: explicit replaces any; implicit replaces only implicit.
- Visual: definition-type icons; precedence indicator when names collide.

### Lexical scoping

> v1: static scope/reference links backed by rnix, enriched with nixd and catalogs when available.

> v2: static scope links resolved from the CST with resolved, ambiguous, open-with, and unresolved states.

- Variable value is determined by enclosing source scope only.
- Visual: static reference resolution, go-to-definition, find-references, scope breadcrumb.

### Global scope

> v1: builtin scope entries from semantic enrichment, offered in search fields and reference resolution.

> v2: static symbol table of builtins and global names used in search fields and reference resolution.

- Outermost scope contains only builtins.
- Direct global names include `builtins`, `derivation`, `import`, `map`, `removeAttrs`, `toString`, and others listed in `builtins.md`.
- Visual: builtin scope group in completion; local bindings ordered before globals.

### Shadowing

> v1: shadowing marker on binding rows with scope/reference links resolved to the active definition.

> v2: shadowing marker on binding rows with static scope links resolved to the active definition.

- `let` and function bindings may shadow builtins or outer bindings.
- `true`, `false`, and `null` are shadowable names.
- Visual: shadowing badge on binding; reference list showing which definition a use resolves to.

### Free variables

> v1: unresolved reference error state in the expression graph with raw text fallback.

> v2: unresolved reference state in the expression graph with static scope links and raw source fallback.

- Imported files cannot reference caller bindings; identifiers must be locally defined or builtin.
- Visual: free-variable error marker in imported files; suggested function parameter rewrite.

## Editor representation notes
- Render function, `let`, `rec`, and `with` scopes as nested regions with explicit boundaries.
- Offer inline binding previews next to references.
- Surface shadowing only as informational unless it changes builtin literal meaning.
- Keep `with` resolution visible; do not silently hide ambiguity.
