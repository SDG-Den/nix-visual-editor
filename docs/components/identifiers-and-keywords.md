# Identifiers, Names, Variables, Keywords

Scope: lexical building blocks for every Nix expression. Source: Nix 2.36 Reference Manual, "Identifiers", "Variables", "Scoping rules".

## Components

### Identifier

> v1: Identifier tokens label containment rows, leaf fields, and expression graph nodes, with scope enrichment resolving lexical names.

> v2: Identifier tokens label source binding rows and expression nodes, and static scope links resolve names to resolved, ambiguous, open-`with`, or unresolved states.

- Form: `[A-Za-z_][A-Za-z0-9_'-]*`.
- Rules: starts with a letter (`a-z`, `A-Z`) or underscore `_`; may contain letters, digits, underscores, apostrophes, and hyphens; must not be a keyword.
- Visual: identifier token with distinct styling from keywords and literals; token contains an apostrophe or hyphen stays one token.

### Variable reference

> v1: Reference node in the expression graph with a scope/reference link to its binding when resolved.

> v2: Variable references are expression graph reference nodes with static scope links in resolved, ambiguous, open-`with`, or unresolved states.

- Form: identifier used as an expression.
- Semantics: resolves to a definition in the enclosing lexical scope; free identifiers abort evaluation.
- Visual: reference node with link to binding, scope breadcrumb, unresolved-reference warning.

### Name

> v1: Attribute names label containment rows, virtual attrpath rows, and leaf field panels, treating identifier and string forms by decoded equality.

> v2: Attribute names label source attrset rows, virtual attrpath containers, and leaf panel fields, with duplicate checks using decoded equality.

- Form: identifier or string literal.
- Use: attribute set attribute names, `let` binding names, `inherit` names.
- Equality: two names match when the underlying character sequence matches, whether written as identifier or string literal.
- Visual: key-position name node; string-form key shows decoded value; duplicate detection compares identifier and string forms.

### Keywords

> v1: Keywords appear as structural syntax in the containment tree and expression graph, such as let, with, rec, inherit, and conditionals.

> v2: Keywords remain source syntax tokens and structural markers in containers and expression nodes, with the dual role of `or` resolved by parser context.

- Reserved: `assert`, `else`, `if`, `in`, `inherit`, `let`, `or`, `rec`, `then`, `with`.
- Caveat: `or` is still accepted as a name in some contexts for backwards compatibility and must not be relied on.
- Visual: keyword highlighting; `or` carries a dual-role marker (selection fallback keyword versus legacy name).

### Definition types

> v1: Scope and reference links distinguish explicit let, rec, and function parameter definitions from with scopes.

> v2: Static scope analysis distinguishes explicit `let`, `rec`, and function parameter bindings from open `with` scopes and records shadowing and replacement relations.

- Explicit definitions: created by `let` expressions, `rec` attribute sets, and function patterns.
- Implicit definitions: created only by `with` expressions.
- Replacement rule: an explicit definition replaces definitions of any type; an implicit definition replaces only another implicit definition.
- Visual: binding origin badge (`let`, `rec`, function parameter, `with`, builtin, global); shadowing and replacement indicators.

### Global scope

> v1: Builtins populate search-first field choices and semantic reference targets for global names.

> v2: Global builtins come from static builtin metadata, form a known reference set for search, and are not attributed to nixd or evaluation.

- The outermost scope contains builtins only.
- `builtins` is an attribute set; several builtins are also exposed as global names (see `builtins.md`).
- Visual: global completion group; builtin names use a different icon from local bindings.

### Static scoping

> v1: Scope enrichment resolves each reference to the innermost compatible definition for expression graph reference links.

> v2: Static scope analysis resolves each reference to the innermost compatible binding and reports resolved, ambiguous, open-`with`, or unresolved states without enrichment attribution.

- Nix is statically scoped; variable values depend only on the enclosing lexical scope.
- Visual: scope tree panel; every reference resolves to the innermost compatible definition.

### Free variables and imports

> v1: Unresolved identifiers in imported files show a semantic error state on the reference node, with raw text fallback.

> v2: Free variables in imported files are unresolved references shown with an error only when no open `with` scope can supply them, while raw source fallback stays available.

- An imported file must not contain free variables; it cannot see the caller's scope.
- Visual: unresolved identifier in an imported file carries a free-variable error label; suggested fix is to turn the file into a function.

## Editor representation notes
- Lexer must treat apostrophe and hyphen as valid identifier continuation characters.
- Reference resolution must distinguish explicit and implicit definitions for shadowing diagnostics.
- Rename and duplicate-name checks must use decoded name equality for string-form keys.
- `or` handling needs parser context, not lexer-level rejection.
