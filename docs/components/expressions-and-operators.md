# Expressions and Operators

Scope: conditionals, assertions, all operators, precedence, associativity, and pipe operators. Source: Nix 2.36 Reference Manual, "Operators", "Conditionals", "Assertions".

## Control expressions

### Conditional

> v1: expression graph conditional node with condition, true, and false pins.

> v2: expression graph conditional node with condition and branch pins, keeping literal attrset branches as attached containers.

- Form: `if condition then branchTrue else branchFalse`.
- Semantics: condition must be boolean; exactly one branch is evaluated.
- Visual: condition block with true and false branch slots; type warning if condition is not boolean.

### Assertion

> v1: expression graph assertion node with condition and body pins.

> v2: expression graph assertion node with condition and body pins, keeping a literal attrset body as an attached container.

- Form: `assert condition; body`.
- Semantics: aborts evaluation with a backtrace when condition is false; otherwise returns body.
- Visual: assertion bar with condition slot, body slot, and failure-message preview.

## Operator table

Precedence 1 binds tightest; precedence 15 binds loosest.

| Precedence | Name | Syntax | Associativity |
|------------|------|--------|---------------|
| 1 | attribute selection | `set.attrpath [ or expr ]` | none |
| 2 | function application | `func expr` | left |
| 3 | arithmetic negation | `-number` | none |
| 4 | has attribute | `expr ? attrpath` | none |
| 5 | list concatenation | `list ++ list` | right |
| 6 | multiplication | `number * number` | left |
| 6 | division | `number / number` | left |
| 7 | subtraction | `number - number` | left |
| 7 | addition | `number + number` | left |
| 7 | string concatenation | `string + string` | left |
| 7 | path concatenation | `path + path` | left |
| 7 | path and string concatenation | `path + string` | left |
| 7 | string and path concatenation | `string + path` | left |
| 8 | logical negation | `! bool` | none |
| 9 | attribute update | `set // set` | right |
| 10 | comparison | `< <= > >=` | none |
| 11 | equality | `== !=` | none |
| 12 | logical conjunction | `bool && bool` | left |
| 13 | logical disjunction | `bool || bool` | left |
| 14 | logical implication | `bool -> bool` | right |
| 15 | pipe forward | `expr |> func` | left |
| 15 | pipe backward | `func <| expr` | right |

> v1: attribute selection: expression graph selection node with reference edges.
> v1: function application: expression graph application node connecting function and argument pins.
> v1: arithmetic negation: expression graph unary operator node.
> v1: has attribute: expression graph operator node with attrpath picker.
> v1: list concatenation: expression graph operator node over list nodes.
> v1: multiplication: expression graph arithmetic operator node.
> v1: division: expression graph arithmetic operator node.
> v1: subtraction: expression graph arithmetic operator node.
> v1: addition: expression graph overloaded operator node.
> v1: string concatenation: expression graph operator node.
> v1: path concatenation: expression graph operator node.
> v1: path and string concatenation: expression graph operator node.
> v1: string and path concatenation: expression graph operator node.
> v1: logical negation: expression graph unary operator node.
> v1: attribute update: expression graph merge node.
> v1: comparison: expression graph operator node with operand type enrichment.
> v1: equality: expression graph operator node with semantic comparison notes.
> v1: logical conjunction: expression graph short-circuiting operator node.
> v1: logical disjunction: expression graph short-circuiting operator node.
> v1: logical implication: expression graph short-circuiting operator node.
> v1: pipe forward: expression graph pipeline chain node or stage edge.
> v1: pipe backward: expression graph pipeline chain node or stage edge.

> v2: attribute selection: expression graph selection node with static scope links and an optional fallback.
> v2: function application: expression graph application node with pins and attached literal attrset argument containers.
> v2: arithmetic negation: expression graph unary operator node.
> v2: has attribute: expression graph operator node with an attrpath picker field.
> v2: list concatenation: expression graph operator node over ordered list nodes.
> v2: multiplication: expression graph arithmetic operator node.
> v2: division: expression graph arithmetic operator node.
> v2: subtraction: expression graph arithmetic operator node.
> v2: addition: expression graph overloaded operator node using syntax-known operand types first, optional evaluation hints second, and open state otherwise.
> v2: string concatenation: expression graph operator node.
> v2: path concatenation: expression graph operator node.
> v2: path and string concatenation: expression graph operator node.
> v2: string and path concatenation: expression graph operator node.
> v2: logical negation: expression graph unary operator node.
> v2: attribute update: expression graph operator node for shallow right-biased merge.
> v2: comparison: expression graph operator node using syntax-known operand types with optional evaluation hints.
> v2: equality: expression graph operator node using syntax-known operand types with optional evaluation hints.
> v2: logical conjunction: expression graph short-circuiting operator node.
> v2: logical disjunction: expression graph short-circuiting operator node.
> v2: logical implication: expression graph short-circuiting operator node.
> v2: pipe forward: visible source syntax expression node with an experimental feature diagnostic when unavailable.
> v2: pipe backward: visible source syntax expression node with an experimental feature diagnostic when unavailable.

## Operator semantics

### Arithmetic

> v1: expression graph operator node for numeric operations with semantic enrichment type badges.

> v2: expression graph operator node for numeric operations with operand type badges from syntax first and optional evaluation hints.

- Operators: `+`, `-`, `*`, `/`.
- Numeric mixing: integer-only operations return integers; any float operand returns float.
- Errors: division by zero; integer overflow outside signed 64-bit range.
- Visual: operator node with operand type badges and constant-folding preview.

### Overloaded addition

> v1: expression graph overloaded operator node with operand-type resolution from enrichment.

> v2: expression graph overloaded operator node resolving operand types from syntax first, optional evaluation hints second, and open state otherwise.

- Numbers: addition.
- Strings: concatenation and context merge.
- Paths: path concatenation; path plus string yields path; string plus path yields string and copies the path into the store.
- Visual: overloaded `+` node shows resolved overload from operand types; store-copy warning for string plus path.

### List concatenation

> v1: expression graph operator node with list child nodes.

> v2: expression graph operator node over ordered list nodes with lazy elements.

- Form: `list1 ++ list2`, right-associative.
- Visual: concatenation node with list preview and lazy element note.

### Attribute update

> v1: expression graph merge node with right-biased keys highlighted.

> v2: expression graph operator node for shallow right-biased merge.

- Form: `set1 // set2`, right-associative, right-biased, shallow, strict in both attribute sets.
- Visual: merge node showing overwritten keys; warning when deep merge is expected.

### Comparison

> v1: expression graph comparison operator node with operand-type enrichment.

> v2: expression graph comparison operator node with operand types from syntax first and optional evaluation hints.

- Semantics: arithmetic for numbers; lexicographic for strings and paths; item-wise lexicographic for lists.
- Visual: comparison node with operand types and result preview.

### Equality

> v1: expression graph equality operator node with type-aware semantic enrichment.

> v2: expression graph equality operator node with operand types from syntax first and optional evaluation hints.

- Semantics: attribute sets compared by names then items; lists by length then items; distinct functions compare false; identical functions may compare true through identity optimization; numbers are type-compatible.
- Visual: equality node with type-aware notes and comparison preview.

### Logical operators

> v1: expression graph short-circuiting operator nodes for logical conjunction, disjunction, and implication.

> v2: expression graph short-circuiting operator nodes for conjunction, disjunction, and implication.

- `&&`: strict in left operand, short-circuits right operand.
- `||`: strict in left operand, short-circuits right operand.
- `->`: strict in left operand, short-circuits right operand.
- Precedence note: `&&` binds tighter than `||`, aligning with disjunctive normal form.
- Visual: short-circuit indicator on right operand; truth-table helper.

### Logical and arithmetic negation

> v1: expression graph unary operator nodes for negation.

> v2: expression graph unary operator nodes for logical and arithmetic negation.

- `! bool`: precedence 8.
- `-number`: unary negation; precedence 3; negative numeric literals parse as this operator.
- Visual: unary operator node wrapping operand; balanced-paren hint.

### Has attribute

> v1: expression graph operator node with an attrpath picker field.

> v2: expression graph operator node with an attrpath picker field.

- Form: `expr ? attrpath`; precedence 4; returns boolean.
- Visual: predicate node with attrpath picker.

### Attribute selection and function application

> v1: expression graph selection and application nodes with precedence-aware grouping.

> v2: expression graph selection and application nodes with precedence-aware grouping and attached containers for literal attrset arguments.

- Selection: precedence 1; optional `or` fallback.
- Application: precedence 2; juxtaposition.
- Visual: chain rendering with grouping controls and parenthesization previews.

### Pipe operators

> v1: expression graph pipeline chain nodes gated on the pipe-operators feature flag.

> v2: visible source syntax expression nodes with an experimental feature diagnostic when the pipe-operators feature is unavailable.

- Forms: `a |> b` means `b a`; `a <| b` means `a b`.
- Status: experimental feature `pipe-operators`; syntax unavailable when feature disabled.
- Visual: pipeline chain view with stages; experimental-feature badge and setting hint when disabled.

## Editor representation notes
- Parse and render expression trees using the documented precedence table.
- Offer explicit parentheses to disambiguate without changing semantics.
- Resolve overloaded operators from known operand types and show the selected behavior.
- Gate pipe operator support on the active experimental feature set.
