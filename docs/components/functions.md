# Functions

Scope: lambda syntax, patterns, application, currying, and callable values. Source: Nix 2.36 Reference Manual, "Functions", "Operators".

## Function patterns

### Identifier pattern

> v1: expression graph function node with a parameter binding and body subgraph.

> v2: expression graph function node with an identifier parameter row derived from syntax.

- Form: `x: body`.
- Semantics: matches any single argument and binds it to `x`.
- Visual: lambda node with parameter chip and body region.

### Set pattern

> v1: expression graph function node with set-pattern parameter fields and semantic enrichment hints.

> v2: expression graph function node with set-pattern parameter rows exposing names and default presence from syntax.

- Form: `{ a, b, c }: body`.
- Semantics: argument must be an attribute set; listed attributes are required unless a default is given; extra attributes are rejected unless `...` is present.
- Visual: parameter table with required/optional markers; extra-attribute error indicator; argument preview.

### Default value

> v1: default expression field on a parameter, rendered as an expression graph node.

> v2: default expression field on a set-pattern parameter row, rendered as an expression node.

- Form: `{ a, b ? expression }: body`.
- Semantics: attribute `b` is optional; default expression is evaluated lazily when needed.
- Visual: default value field attached to the parameter row; empty default expression slot shows editor.

### Ellipsis

> v1: rest parameter marker on the function node, with accepted extras shown via semantic enrichment.

> v2: open rest parameter marker on the function node with no closed list of accepted extras.

- Form: `{ a, b, ... }: body`.
- Semantics: allows additional attributes in the argument set.
- Visual: rest-parameter toggle; preview of accepted extra attributes.

### `@` binding

> v1: scope binding chip on the function node with scope/reference links to parameter bindings.

> v2: scope binding on the function node with static scope and reference links to parameter bindings.

- Forms: `args@{ a, b, ... }: body` and `{ a, b, ... } @ args: body`.
- Semantics: `args` binds the whole argument set as passed; it does not include default values filled in by the pattern.
- Scope: all parameter bindings, defaults, and the `@` binding are in scope across the entire function expression.
- Visual: argument-set binding chip; scope links from defaults to parameter bindings; note when a default is not present in `args`.

## Application and currying

### Function application

> v1: expression graph application node connecting function and argument pins.

> v2: expression graph application node with pins for function and argument, keeping literal attrset arguments as attached containers.

- Form: `func argument`, whitespace-separated, left-associative, precedence level 2.
- Rule: list elements and nested argument positions may need parentheses.
- Visual: application node with function slot and argument slot; left-associative chain rendering; parenthesis suggestions.

### Currying

> v1: chained expression graph application nodes or a function node with ordered argument slots.

> v2: chained expression graph application nodes with ordered argument slots.

- Form: `x: y: body` or nested set patterns.
- Semantics: functions take one argument; multi-argument behavior is currying; partial application returns a function.
- Visual: curried call chain with partially filled argument indicators.

### Callable values

> v1: callable marker on expression graph function, builtin, and functor container nodes.

> v2: callable marker on function, builtin, and `__functor` set nodes, where `__functor` is a callable self-reference.

- Kinds: user-defined functions, builtin functions, attribute sets with `__functor`.
- Visual: callable badge on function nodes, builtin nodes, and functor sets; argument signature tooltip where available.

### Function metadata

> v1: semantic enrichment for function signature hints, builtin docs, and argument search choices.

> v2: function metadata separating syntax, static builtin catalog data, and optional evaluation, with `functionArgs` reporting set-pattern names and default presence only.

- `builtins.functionArgs f` returns a set of formal set-pattern parameters mapped to whether they have defaults; plain identifier lambdas return `{}`.
- `builtins.isFunction` tests function values.
- Visual: signature hint derived from `functionArgs`; docs popover for builtins; argument completion for set-pattern calls.

## Limits of function syntax
- Functions have no names; bind to a `let` or attribute to name them.
  > v1: expression graph function nodes; naming appears through binding or attribute reference links.
  > v2: expression graph function nodes with names shown through static binding and reference links.
- No pattern matching on literal values besides set destructuring.
  > v1: set-pattern parameter fields only; unsupported pattern syntax uses raw text fallback.
  > v2: set-pattern parameter rows only, with unsupported pattern syntax kept as raw source.
- No multiple clauses or guards.
  > v1: a single expression graph function node; clause or guard syntax uses raw text fallback.
  > v2: a single expression graph function node, with clause or guard syntax kept as raw source.
- No optional default without a set pattern.
  > v1: default expression fields exist only on set-pattern parameter rows; otherwise raw text fallback.
  > v2: default expression fields exist only on set-pattern parameter rows, with other syntax kept as raw source.
- Visual: syntax suggestions point to `let` binding or set-pattern rewrite when users attempt unsupported forms.

## Module function pattern
- Module functions use set patterns such as `{ config, lib, pkgs, ... }: { ... }`.
  > v1: expression graph set-pattern function node with module arguments shown via semantic enrichment.
  > v2: expression graph set-pattern function node with module arguments recognized only in known module contexts.
- Module argument passing inspects the function signature with `builtins.functionArgs`; only explicitly named parameters are passed.
  > v1: semantic enrichment marks recognized module argument fields and unresolved names.
  > v2: module argument fields come from static `functionArgs` metadata, with module arguments distinct from lexical bindings and unresolved names marked.
- Using `args@{ ... }` receives only the named module arguments, not the full module argument set.
  > v1: `@` binding shown as a scope/reference link limited to named module arguments.
  > v2: the `@` binding has a static scope link limited to named module arguments.
- Cross-reference: `modules.md`.
- Visual: module header displays recognized arguments; missing named argument warning; `...` recommendation for forward compatibility.
