# Builtins

Scope: built-in values and functions available through `builtins` and the global scope. Source: Nix 2.36 Reference Manual, "Built-ins".

## Access model

### `builtins` attribute set

> v1: searchable catalog root attached as semantic enrichment on expression graph reference nodes.

> v2: `builtins` is a closed catalog root for builtin references backed by static versioned builtin metadata.

- Contains every built-in function and constant.
- Feature detection pattern: `builtins ? name` checks availability across Nix versions.
- Visual: `builtins` completion root; attributes carry signature, doc summary, feature gate, and purity badges.

### Global aliases

> v1: global scope entries exposed as searchable reference links in the expression graph.

> v2: Global aliases are reference nodes backed by static builtin metadata for the closed global builtin set.

- Exposed directly in global scope: `derivation`, `derivationStrict`, `abort`, `baseNameOf`, `break`, `dirOf`, `false`, `fetchGit`, `fetchMercurial`, `fetchTarball`, `fetchTree`, `fromTOML`, `import`, `isNull`, `map`, `null`, `placeholder`, `removeAttrs`, `scopedImport`, `throw`, `toString`, `true`.
- Visual: global symbol completion mirrors the `builtins` entries with a global-scope icon.

## Arithmetic and numbers

- `add e1 e2`: sum of two numbers.
  > v1: expression graph call node with numeric operand pins and result preview.
  > v2: `add` is a builtin call node with a static signature and an optional derived result with provenance and state.
- `sub e1 e2`: difference.
  > v1: expression graph call node with numeric operand pins and result preview.
  > v2: `sub` is a builtin call node with a static signature and an optional derived result with provenance and state.
- `mul e1 e2`: product.
  > v1: expression graph call node with numeric operand pins and result preview.
  > v2: `mul` is a builtin call node with a static signature and an optional derived result with provenance and state.
- `div e1 e2`: quotient; division by zero errors.
  > v1: expression graph call node with numeric operand pins and zero-divisor error state.
  > v2: `div` is a builtin call node with a static signature and an optional derived result with provenance and error state for division by zero.
- `ceil number`, `floor number`: integer conversion with bounds errors.
  > v1: expression graph call nodes with numeric argument pin and bounds warning.
  > v2: `ceil` and `floor` are builtin call nodes with static signatures and optional derived results with bounds error states.
- `lessThan e1 e2`: comparison predicate.
  > v1: expression graph comparison node with boolean result edge.
  > v2: `lessThan` is a builtin call node with a static signature and an optional derived boolean result with provenance and state.
- `bitAnd e1 e2`, `bitOr e1 e2`, `bitXor e1 e2`: integer bitwise operations.
  > v1: expression graph bitwise operator nodes with integer operand pins.
  > v2: `bitAnd`, `bitOr`, and `bitXor` are builtin call nodes, not operators, with static signatures and optional derived results.
- Visual: numeric operator call nodes with typed argument slots; overflow and divisor checks where constants are known.

## Comparison and types

- `typeOf e`: type name string.
  > v1: expression graph call node with inferred type result preview.
  > v2: `typeOf` is a builtin call node with a static signature and an optional derived type-name result with provenance and state.
- `isAttrs e`, `isBool e`, `isFloat e`, `isFunction e`, `isInt e`, `isList e`, `isNull e`, `isPath e`, `isString e`: type predicates.
  > v1: expression graph predicate nodes with inferred argument type state.
  > v2: These are builtin call nodes with static signatures and optional derived boolean results, not static type metadata.
- `tryEval e`: returns `{ success; value; }` and catches evaluation errors.
  > v1: expression graph call node with success and error branch outputs.
  > v2: `tryEval` is a builtin call node returning one attrset `{ success; value; }` with an optional derived result.
- Visual: type predicate chips with inferred-argument feedback; `tryEval` node showing success/error branches.

## Strings and text

- `baseNameOf x`, `dirOf s`: path and string base/directory extraction.
  > v1: expression graph call nodes with path and string input pins.
  > v2: `baseNameOf` and `dirOf` are builtin call nodes with static signatures and optional derived string results with state.
- `concatStringsSep separator list`: join strings.
  > v1: expression graph call node with separator and list pins and string preview.
  > v2: `concatStringsSep` is a builtin call node with a static signature and an optional derived string result with provenance and state.
- `replaceStrings from to s`: replace occurrences.
  > v1: expression graph call node with from, to, and string pins and replacement preview.
  > v2: `replaceStrings` is a builtin call node with a static signature and an optional derived string result with state.
- `stringLength e`: byte length.
  > v1: expression graph call node with string input pin and integer result preview.
  > v2: `stringLength` is a builtin call node with a static signature and an optional derived integer result with state.
- `substring start len s`: slice.
  > v1: expression graph call node with start, length, and string pins.
  > v2: `substring` is a builtin call node with a static signature and an optional derived string result with bounds state.
- `match regex str`: POSIX extended regular expression match returning capture list or null.
  > v1: expression graph call node with regex field and capture list preview.
  > v2: `match` is a builtin call node with a static signature and an optional derived capture-list result with state.
- `split regex str`: split on regular expression.
  > v1: expression graph call node with regex field and list result preview.
  > v2: `split` is a builtin call node with a static signature and an optional derived list result with provenance and state.
- `splitVersion s`, `compareVersions s1 s2`: version parsing and comparison.
  > v1: expression graph call nodes with version string pins and comparison preview.
  > v2: `splitVersion` and `compareVersions` are builtin call nodes with static signatures and optional derived results with state.
- `parseDrvName s`: split derivation name into name and version.
  > v1: expression graph call node with derivation name split preview.
  > v2: `parseDrvName` is a builtin call node with a static signature and an optional derived name and version result with state.
- `fromJSON e`, `toJSON e`: JSON conversion.
  > v1: expression graph call nodes with structured JSON editor and value preview.
  > v2: `fromJSON` and `toJSON` are builtin call nodes with static signatures and optional derived conversion results with state.
- `fromTOML e`: TOML conversion; timestamp parsing gated by `parse-toml-timestamps`.
  > v1: expression graph call node with structured TOML editor and feature gate badge.
  > v2: `fromTOML` is a builtin call node with a static feature-gated signature and an optional derived conversion result with state.
- `toXML e`: XML representation.
  > v1: expression graph call node with structured XML preview.
  > v2: `toXML` is a builtin call node with a static signature and an optional derived XML result with state.
- `hashString type s`, `hashFile type p`: md5, sha1, sha256, sha512 hashes.
  > v1: expression graph call nodes with hash algorithm search field and hash preview.
  > v2: `hashString` and `hashFile` are builtin call nodes with static signatures and optional derived hash results with state.
- `convertHash args`: hash format conversion (base16, nix32, base64, sri).
  > v1: expression graph call node with hash format search field and conversion preview.
  > v2: `convertHash` is a builtin call node with a static signature and an optional derived conversion result with state.
- `toString e`: coercion to string.
  > v1: expression graph call node with coercion preview badge.
  > v2: `toString` is a builtin call node whose coercion result is evaluation-dependent derived data with provenance and state.
- `toPath s`: legacy string-to-path conversion.
  > v1: legacy expression graph call node with string-to-path coercion warning.
  > v2: `toPath` is a legacy builtin call node whose coercion result is evaluation-dependent derived data with state.
- `toFile name s`: add a file to the store using string context.
  > v1: expression graph call node with string context dependency indicator.
  > v2: `toFile` is a builtin call node whose store file and string context are evaluation-dependent derived data, not static metadata.
- `unsafeDiscardStringContext s`, `hasContext s`, `getContext s`, `appendContext s context`: string context inspection and manipulation.
  > v1: expression graph call nodes with string context inspector chips and discard warning.
  > v2: These are builtin call nodes over evaluation-dependent string context, and `appendContext` takes a context map.
- Visual: text nodes with regex preview and replacement preview; hash and JSON/TOML editors; context inspector.

## Lists

- `all pred list`, `any pred list`: quantified predicates with short-circuit.
  > v1: expression graph call nodes with predicate and list pins and boolean preview.
  > v2: `all` and `any` are builtin call nodes with static signatures and optional derived boolean results with state.
- `concatLists lists`, `concatMap f list`: flattening and mapping.
  > v1: expression graph call nodes with list input pins and flattened list preview.
  > v2: `concatLists` and `concatMap` are builtin call nodes with static signatures and optional derived list results with state.
- `elem x xs`, `elemAt xs n`: membership and indexing.
  > v1: expression graph call nodes with element and list pins and bounds warning.
  > v2: `elem` and `elemAt` are builtin call nodes with static signatures and optional derived results with provenance, state, and bounds errors.
- `filter f list`: select matching elements.
  > v1: expression graph call node with predicate and list pins and filtered list preview.
  > v2: `filter` is a builtin call node with a static signature and an optional derived filtered list result with state.
- `foldl' op nul list`: strict left fold.
  > v1: expression graph call node with operator, initial value, and list pins.
  > v2: `foldl'` is a builtin call node with a static signature and an optional derived fold result with provenance and state.
- `genList generator length`: generate by index.
  > v1: expression graph call node with generator and length pins and generated list preview.
  > v2: `genList` is a builtin call node with a static signature and an optional derived generated list result with state.
- `groupBy f list`: group into attribute set by key function.
  > v1: expression graph call node with key function and list pins and grouped attrset preview.
  > v2: `groupBy` is a builtin call node with a static signature and an optional derived grouped attrset result with state.
- `head list`, `tail list`, `length e`: list access and size.
  > v1: expression graph call nodes with list input pin and bounds or size preview.
  > v2: `head`, `tail`, and `length` are builtin call nodes with static signatures and optional derived results with state and bounds errors.
- `map f list`: apply function to each element.
  > v1: expression graph call node with function and list pins and mapped list preview.
  > v2: `map` is a builtin call node with a static signature and an optional derived mapped list result with provenance and state.
- `partition pred list`: split into matching and non-matching lists.
  > v1: expression graph call node with predicate and list pins and split list outputs.
  > v2: `partition` is a builtin call node with a static signature and an optional derived split-list result with state.
- `sort comparator list`: sort with comparator.
  > v1: expression graph call node with comparator and list pins and sorted list preview.
  > v2: `sort` is a builtin call node with a static signature and an optional derived sorted list result with provenance and state.
- `zipAttrsWith f list`: combine attribute sets in a list.
  > v1: expression graph call node with function and list of sets pins.
  > v2: `zipAttrsWith` is a builtin call node with a static signature and an optional derived attrset result with state.
- `catAttrs attr list`: collect one attribute from each set.
  > v1: expression graph call node with attribute name and list pins.
  > v2: `catAttrs` is a builtin call node with a static signature and an optional derived list result with state.
- Visual: list pipeline previews; index bounds warnings; element type inference.

## Attribute sets

- `attrNames set`, `attrValues set`: sorted names and corresponding values.
  > v1: expression graph call nodes with attrset reference pin and sorted list preview.
  > v2: `attrNames` and `attrValues` are builtin call nodes with static signatures and optional derived sorted list results with state.
- `getAttr s set`, `hasAttr s set`: dynamic access and membership.
  > v1: expression graph call nodes with name search field and attrset reference pin.
  > v2: `getAttr` and `hasAttr` are builtin call nodes with static signatures and optional derived results with provenance and state.
- `intersectAttrs e1 e2`: keep attributes present in both sets.
  > v1: expression graph call node with two attrset reference pins and result preview.
  > v2: `intersectAttrs` is a builtin call node with a static signature and an optional derived attrset result with state.
- `listToAttrs e`: build set from `{ name; value; }` entries.
  > v1: expression graph call node with entry list pin and attrset container preview.
  > v2: `listToAttrs` is a builtin call node with a static signature and an optional derived attrset result with provenance and state.
- `mapAttrs f set`: map function over values.
  > v1: expression graph call node with function and attrset reference pins.
  > v2: `mapAttrs` is a builtin call node with a static signature and an optional derived attrset result with state.
- `removeAttrs set list`: remove named attributes.
  > v1: expression graph call node with attrset reference and name list pins.
  > v2: `removeAttrs` is a builtin call node with a static signature and an optional derived attrset result with state.
- `zipAttrsWith f list`: combine list of sets.
  > v1: expression graph call node with function and list of sets pins.
  > v2: `zipAttrsWith` is a builtin call node with a static signature and an optional derived attrset result with state.
- `unsafeGetAttrPos s set`: source position metadata for an attribute.
  > v1: expression graph call node with source position jump to attribute location.
  > v2: `unsafeGetAttrPos` is a builtin call node whose source position result may be unavailable and is derived with provenance and state.
- Visual: set table transformations with key and value type previews; source position jump for `unsafeGetAttrPos`.

## Functions and evaluation helpers

- `functionArgs f`: formal parameter map with default flags.
  > v1: expression graph call node with formal parameter schema enrichment.
  > v2: `functionArgs` is a builtin call node reporting set-pattern names and default presence only, derived from function syntax with state.
- `genericClosure attrset`: transitive closure over `startSet` and `operator`.
  > v1: expression graph call node with startSet and operator pins and closure preview.
  > v2: `genericClosure` is a builtin call node with a static signature and an optional derived closure result with provenance and state.
- `seq e1 e2`, `deepSeq e1 e2`: strictness control.
  > v1: expression graph call nodes enforcing evaluation order edges.
  > v2: `seq` and `deepSeq` are builtin call nodes represented as strictness annotations, not evaluation-order edges.
- `tryEval e`: error-catching evaluation.
  > v1: expression graph call node with success and error branch outputs.
  > v2: `tryEval` is a builtin call node returning one attrset `{ success; value; }` with an optional derived result.
- `trace e1 e2`, `traceVerbose e1 e2`: debug tracing.
  > v1: expression graph call nodes with trace output indicator.
  > v2: `trace` and `traceVerbose` are builtin call nodes whose trace messages are runtime output, not source nodes.
- `warn e1 e2`: warning emission.
  > v1: expression graph call node with warning message preview.
  > v2: `warn` is a builtin call node whose warning message is runtime output, not source metadata.
- `addErrorContext context value`: attach context to errors.
  > v1: expression graph call node with error context annotation on its value edge.
  > v2: `addErrorContext` is a builtin call node attaching context metadata to errors, not a source node.
- `break v`: enter debugger in debug mode, otherwise return value.
  > v1: expression graph call node with debugger marker and value passthrough.
  > v2: `break` is a builtin call node whose debugger behavior is runtime state in debug mode.
- `abort s`, `throw s`: evaluation termination with message.
  > v1: expression graph termination nodes with error message preview.
  > v2: `abort` and `throw` are builtin call nodes whose termination messages are evaluation-dependent, not static source data.
- Visual: debug and error nodes with message previews; trace output indicators.

## Paths, filesystem, and fetching

- `path args`: copy a path to the store with name, filter, recursive options.
  > v1: expression graph call node with source path and store copy options fields.
  > v2: `path` is a builtin call node with a static signature and an optional derived store-copy result with provenance and state.
- `filterSource e1 e2`: copy tree with predicate filter.
  > v1: expression graph call node with filter predicate and path pins.
  > v2: `filterSource` is a builtin call node with a static signature and an optional derived filtered tree result with state.
- `pathExists path`, `readDir path`, `readFile path`, `readFileType p`, `hashFile type p`: filesystem reads.
  > v1: expression graph call nodes with path pin and IFD badge on read calls.
  > v2: These are builtin call nodes with static signatures and optional derived filesystem read results with state and IFD implications.
- `findFile search-path lookup-path`: resolve lookup path.
  > v1: expression graph call node with search path and lookup pins.
  > v2: `findFile` is a builtin call node with a static signature and an optional derived path result with provenance and state.
- `storePath path`: reference an existing store path.
  > v1: expression graph call node with store path reference preview.
  > v2: `storePath` is a builtin call node whose store-path reference is optional derived data with provenance and state.
- `fetchurl arg`: download a file.
  > v1: fetch expression node with URL and hash fields and network indicator.
  > v2: `fetchurl` is a builtin call node with a static signature and optional derived download results with provenance and state.
- `fetchTarball args`: download and unpack a tarball.
  > v1: fetch expression node with URL, hash fields, and unpack option.
  > v2: `fetchTarball` is a builtin call node with URL and hash arguments, no unpack option, and optional derived download results with state.
- `fetchGit args`: fetch a git repository.
  > v1: fetch expression node with repository URL, rev, and hash fields.
  > v2: `fetchGit` is a builtin call node with git-specific fields including `narHash`, not generic content hash fields, and optional derived results with state.
- `fetchMercurial`: fetch a Mercurial repository.
  > v1: fetch expression node with repository URL and rev fields.
  > v2: `fetchMercurial` is a builtin call node with Mercurial-specific fields and optional derived results with provenance and state.
- `fetchTree input`: fetch a tree using a typed source spec; gated by `fetch-tree` or `flakes`.
  > v1: fetch expression node with typed source spec form and feature gate badge.
  > v2: `fetchTree` is a builtin call node with a typed source-spec argument, a static feature gate, and optional derived results with state.
- `fetchClosure args`: fetch a store path closure; gated by `fetch-closure`.
  > v1: fetch expression node with store path, hash, and feature gate badge.
  > v2: `fetchClosure` is a builtin call node with a static feature-gated signature and optional derived closure results with state.
- Visual: fetch nodes with source-type forms, hash fields, and cache or network indicators; IFD badge on read calls that can realise derivations.

## Derivations and store outputs

- `derivation attrs`: create a store derivation (see `derivations.md`).
  > v1: derivation call node with structured attribute set form and output edges.
  > v2: `derivation` is a builtin call node whose literal attrset argument is a container and whose output previews are optional derived values with state.
- `derivationStrict attrs`: internal strict derivation builder.
  > v1: internal derivation call node with structured attribute set form.
  > v2: `derivationStrict` is a builtin call node whose literal attrset argument is a container and whose outputs are optional derived values with state.
- `placeholder output`: placeholder string for a derivation output.
  > v1: expression graph call node with output placeholder chip.
  > v2: `placeholder` is a builtin call node whose placeholder string result is optional derived data with state.
- `outputOf derivation-reference output-name`: reference a derivation output.
  > v1: expression graph reference node to a derivation output with output selector.
  > v2: `outputOf` is a builtin call node whose resolved output reference is optional derived data with provenance and state.
- `addDrvOutputDependencies s`: mark derivation output dependencies.
  > v1: expression graph call node with output dependency context marker.
  > v2: `addDrvOutputDependencies` is a builtin call node over evaluation-dependent string context with optional derived state.
- `unsafeDiscardOutputDependency s`: remove output dependency context.
  > v1: expression graph call node with discard context warning.
  > v2: `unsafeDiscardOutputDependency` is a builtin call node over evaluation-dependent string context with optional derived state.
- Visual: derivation call node with structured attribute form; placeholder and output reference chips.

## Flakes

- `getFlake args`: fetch a flake and return outputs plus metadata; gated by `flakes`; requires locked reference in pure evaluation.
  > v1: expression graph call node with flake reference search field and lock state badge.
  > v2: `getFlake` is a builtin call node gated by flakes, requiring a locked reference in pure evaluation and producing optional derived outputs with state.
- `parseFlakeRef flake-ref`: parse flake reference; gated by `flakes`.
  > v1: expression graph call node with flake reference input and parsed attrset preview.
  > v2: `parseFlakeRef` is a feature-gated builtin call node with an optional derived attrset result with state.
- `flakeRefToString attrs`: render flake reference; gated by `flakes`.
  > v1: expression graph call node with flake ref fields and rendered string preview.
  > v2: `flakeRefToString` is a feature-gated builtin call node with an optional derived string result with state.
- Visual: flake reference input with type detection; locked or unlocked state badge.

## Constants and runtime metadata

- `builtins`: all built-ins.
  > v1: searchable catalog root for built-in reference nodes in the expression graph.
  > v2: `builtins` is a read-only closed catalog root of static builtin metadata.
- `true`, `false`, `null`: constant values.
  > v1: literal nodes in the expression graph with direct constant editing.
  > v2: `true`, `false`, and `null` are literal nodes in the expression graph, not derived metadata.
- `currentSystem`: evaluation system string; unavailable in pure evaluation.
  > v1: literal metadata field with purity unavailable warning.
  > v2: `currentSystem` is an impure builtin whose runtime value is evaluation-dependent and unavailable in pure evaluation.
- `currentTime`: evaluation timestamp seconds; unavailable in pure evaluation.
  > v1: literal metadata field with purity unavailable warning.
  > v2: `currentTime` is an impure builtin whose runtime timestamp is evaluation-dependent and unavailable in pure evaluation.
- `getEnv s`: environment variable value; impure and unavailable in pure evaluation.
  > v1: impure expression graph call node with environment variable search field.
  > v2: `getEnv` is an impure builtin call node whose variable names are open with suggestions and whose value is evaluation-dependent.
- `nixPath`: search path list.
  > v1: metadata field showing search path list entries.
  > v2: `nixPath` is a builtin value whose search path list is runtime context metadata with provenance.
- `nixVersion`: Nix version string.
  > v1: metadata field showing Nix version string.
  > v2: `nixVersion` is read-only builtin metadata from the active Nix runtime with provenance.
- `langVersion`: Nix language version integer.
  > v1: metadata field showing language version integer.
  > v2: `langVersion` is read-only builtin metadata from the active Nix runtime with provenance.
- `storeDir`: store directory string.
  > v1: metadata field showing store directory string.
  > v2: `storeDir` is read-only builtin metadata from the active Nix runtime with provenance.
- `storePath path`: existing store path reference.
  > v1: expression graph reference node to an existing store path.
  > v2: `storePath` is a builtin call node whose store-path reference is optional derived data with provenance and state.
- `import path`: load a Nix file; see `evaluation-and-imports.md`.
  > v1: import node with file reference edge in the file overview and expression graph.
  > v2: `import` is a builtin call node represented as an import node, with literal targets resolved by static analysis and dynamic targets derived with state.
- `scopedImport scope path`: import with an explicit scope; no memoization.
  > v1: import node with explicit scope link and file reference edge.
  > v2: `scopedImport` is a builtin call node represented as an import node with an explicit scope link and static literal-target resolution where available.
- Visual: environment and version facts panel; purity warnings on impure entries.

## Editor representation notes
- Build the builtins catalog from a versioned schema, not hardcoded completions.
- Show signatures, argument names, and short docs in a hover card.
- Mark experimental and impure builtins; check `builtins ? name` for version compatibility.
- Provide structured editors for high-frequency builtins such as `derivation`, `fetchTree`, `fromJSON`, and `concatStringsSep`.
