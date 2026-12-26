# Evaluation, Imports, and Import From Derivation

Scope: lazy evaluation model, strictness, import behavior, scoped imports, IFD, and evaluation helpers. Source: Nix 2.36 Reference Manual, "Evaluation", "Builtins", "Import From Derivation".

## Evaluation model

### Values and weak head normal form

> v1: Expression graph nodes with optional semantic evaluation preview and raw text fallback.

> v2: Expression graph nodes with optional evaluation previews carrying provenance and state, not assumed enrichment.

- Evaluation reduces expressions to values.
- Weak head normal form: outermost constructor evaluated; inner values may remain unevaluated.
- Visual: optional evaluation step preview for selected expressions; do not attempt full evaluation by default.

### Laziness and thunks

> v1: Binding scope and reference edges in the expression graph with optional semantic enrichment.

> v2: Binding scope and reference edges in the expression graph with optional evaluation previews.

- Call-by-need semantics.
- Results stored in `let` bindings, attribute set values, and function parameters; function call results are not shared unless bound.
- Visual: dependency graph between bindings; note that evaluation order is unspecified.

### Strictness

> v1: Expression graph node pins and edges annotated with strictness from semantic enrichment.

> v2: Expression graph nodes and builtin call arguments annotated from syntax and optional evaluation state.

- Some operations require weak head normal form of arguments: operators, matching, conditionals on their condition, set patterns on their argument type.
- Set patterns do not force attribute values.
- `seq` and `deepSeq` control strictness explicitly.
- Visual: strictness indicators on expression nodes and builtin arguments.

### Evaluation order

> v1: Data dependency edges between expression graph nodes.

> v2: Data dependency edges between expression graph nodes; sequence order is not evaluation order.

- Order is unspecified except for data dependencies and side effects such as tracing.
- Visual: data-dependency edges; avoid implying a fixed execution schedule.

### Errors

> v1: Semantic enrichment error markers on expression nodes with cycle detection in reference edges.

> v2: Optional evaluation-reported error markers on expression nodes, with cycles treated as neutral fixed points unless an error is established.

- Infinite recursion: value depends on itself; reported as evaluation error.
- Stack overflow: call depth exceeds `max-call-depth`.
- Type errors occur when expressions are forced.
- Visual: error gutter markers; cycle detection in binding graph; recursion depth hints.

## Imports

### `import`

> v1: File overview import edge with open-file action and semantic free-variable diagnostics.

> v2: Expression call node with a static file overview import edge when the path is literal; dynamic paths remain unresolved.

- Form: `import path` or `import ./directory`.
- Semantics: load, parse, and return expression from a Nix file.
- Directory argument: uses `default.nix` when present.
- Free variables: imported files cannot access the caller's scope and must define or bind every identifier they use.
- Memoization: `import` memoizes evaluation results.
- Function pattern: pass dependencies as function arguments to imported files.
- Visual: import edge in file graph; open-file action; free-variable diagnostics; function-argument quick fix.

### `scopedImport`

> v1: File overview import edge with an attached scope field panel and semantic memoization warning.

> v2: Expression call node with an attached scope argument and a file overview import edge when the path is literal.

- Form: `scopedImport scope path`.
- Semantics: like `import` with explicit scope supplied.
- Difference: does not memoize evaluation results.
- Visual: scope editor attached to import node; non-memoized warning.

### Import graph

> v1: File overview nodes and import edges across files with unresolved path markers.

> v2: File overview import nodes and unresolved reference edges, with static edges only when paths are literal and cycles treated as neutral.

- Imports form a static file dependency graph.
- Visual: dependency graph across files; cycle detection; unresolved path markers.

## Import From Derivation

### Triggering builtins

> v1: Expression graph call nodes marked for IFD dependencies, with file overview edges to the source derivation.

> v2: IFD is potential or evaluation-reported on call nodes and never triggered automatically on read calls.

- Filesystem-reading or parsing builtins called with a store path that must be realised:
  - `import`
    > v1: IFD-marked import edge in the file overview.
    > v2: Expression call node with a static import edge when the path is literal and evaluation-reported IFD potential.
  - `builtins.readFile`
    > v1: IFD-marked expression graph call node with a file overview source edge.
    > v2: Expression call node with a path data reference edge when the path is literal and evaluation-reported IFD potential.
  - `builtins.readFileType`
    > v1: IFD-marked expression graph call node with a source path type check.
    > v2: Expression call node with a path data reference edge when the path is literal and evaluation-reported IFD potential.
  - `builtins.readDir`
    > v1: IFD-marked expression graph call node with a directory source edge.
    > v2: Expression call node with a path data reference edge when the directory path is literal and evaluation-reported IFD potential.
  - `builtins.pathExists`
    > v1: IFD-marked expression graph call node with a path existence check.
    > v2: Expression call node with a path data reference edge when the path is literal and evaluation-reported IFD potential.
  - `builtins.filterSource`
    > v1: IFD-marked expression graph call node with a filtered source edge.
    > v2: Expression call node with a path data reference edge when the path is literal; no filter edge label is invented.
  - `builtins.path`
    > v1: IFD-marked expression graph call node with a store path source edge.
    > v2: Expression call node with a path data reference edge when the path is literal and evaluation-reported IFD potential.
  - `builtins.hashFile`
    > v1: IFD-marked expression graph call node with a hashed source edge.
    > v2: Expression call node with a path data reference edge when the path is literal; no hash edge label is invented.
  - `builtins.scopedImport`
    > v1: IFD-marked scoped import edge in the file overview.
    > v2: Expression call node with a static import edge when the path is literal and evaluation-reported IFD potential.
- Evaluation pauses while the store object is realised, then resumes.
- Visual: IFD badge on triggering call nodes; dependency edge from read call to derivation; performance warning.

### IFD control

> v1: Semantic status panel and warning badge on IFD-dependent nodes.

> v2: IFD permission is workspace evaluation context with explicit policy state, not semantic enrichment.

- `allow-import-from-derivation` configuration setting disables IFD when false.
- Visual: status panel showing whether IFD is permitted; block-level warning when code relies on IFD.

## Evaluation helper builtins

- `builtins.tryEval e`: returns `{ success; value; }`.
  > v1: Expression graph call node with optional success branch preview.
  > v2: Expression call node with optional evaluation preview of success and value results.
- `builtins.abort s`, `builtins.throw s`: terminate evaluation with message.
  > v1: Expression graph error nodes with attached message previews.
  > v2: Expression call nodes with optional evaluation-reported error message previews.
- `builtins.trace e1 e2`, `builtins.traceVerbose e1 e2`: emit trace output while returning `e2`.
  > v1: Expression graph call nodes with trace message previews.
  > v2: Expression call nodes with optional evaluation previews of trace output.
- `builtins.warn e1 e2`: emit warning while returning `e2`.
  > v1: Expression graph call node with a warning message preview.
  > v2: Expression call node with optional evaluation preview of a warning message.
- `builtins.addErrorContext context value`: append context to errors raised while evaluating value.
  > v1: Expression graph call node with semantic error context annotation.
  > v2: Expression call node with optional evaluation-raised error context annotation.
- `builtins.break v`: enter debugger when debug mode active.
  > v1: Expression graph call node with debugger hint from semantic enrichment.
  > v2: Expression call node with debugger hint from runtime external context.
- `builtins.seq e1 e2`, `builtins.deepSeq e1 e2`: strictness forcing.
  > v1: Expression graph call nodes with strictness pins on arguments.
  > v2: Expression call nodes annotated as strictness forcing, not evaluation-order edges.
- `builtins.unsafeGetAttrPos name set`: source position metadata for attribute definitions.
  > v1: Expression graph call node with source position jump to definition.
  > v2: Expression call node with a static source position jump to attribute definitions.
- Visual: error, trace, and warning nodes with attached message previews; `tryEval` success branch visualization; source position jump.

## Purity controls

- Pure evaluation mode restricts mutable filesystem access, network access, and impure builtins.
  > v1: Semantic purity status indicator in the workspace with gating on impure operations.
  > v2: Workspace evaluation context state gating impure operations, not semantic enrichment.
- Flakes use pure evaluation by default.
  > v1: Semantic purity status indicator on flake files.
  > v2: Workspace evaluation context policy for flake files, not semantic enrichment.
- `--impure` relaxes purity.
  > v1: Workspace semantic mode indicator with impurity warnings.
  > v2: Workspace evaluation context mode change with explicit state and impurity warnings.
- Restricted evaluation mode restricts file access further.
  > v1: Semantic purity status indicator with file access gating warnings.
  > v2: Workspace evaluation context mode restricting file access with explicit state.
- Visual: purity indicator in the workspace; inline gating on impure operations.

## Editor representation notes
- Prefer static analysis and targeted evaluation previews over evaluating whole files.
- Mark IFD and impure operations clearly; never run them implicitly from preview UI.
- Render the import graph and unresolved-free-variable diagnostics.
- Keep evaluation model notes attached to strictness-relevant nodes.
