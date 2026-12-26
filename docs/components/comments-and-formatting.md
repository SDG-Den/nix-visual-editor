# Comments, Documentation Comments, and Formatting

Scope: comment syntax, comment placement, documentation conventions, and layout rules. Source: Nix 2.36 Reference Manual, "Comments", "Language Constructs"; ecosystem formatting conventions.

## Comment forms

### Line comment

> v1: Comment block attached to the following or preceding source-anchored node and preserved on edits.

> v2: Line comments are source trivia owned only by source syntax nodes with a valid comment anchor.

- Form: `#` through end of line.
- Placement: own line, after an expression, or inside whitespace between tokens.
- Visual: comment token attached to the following or preceding syntax node; preserve on format and move operations.

### Block comment

> v1: Comment block with delimiter highlighting and non-nesting warning state.

> v2: Block comments are source trivia where nesting is legal and closes at the first `*/`, with a descriptive hint rather than an error and no escape sequence.

- Form: `/*` through the next `*/`.
- Nesting: block comments do not nest; `/* /* */` closes at the first `*/`.
- Visual: block comment node with delimiter highlighting; nested-delimiter error hint; escaping workaround tip.

## Comment attachment and rendering

- Own-line comment immediately preceding a binding or expression attaches as leading documentation.
  > v1: Leading comment block anchored to the binding or expression node.
  > v2: Own-line leading comment blocks are owned only by source syntax nodes with a valid comment anchor.
- Trailing comment after `;` or expression attaches as trailing annotation.
  > v1: Trailing comment block anchored to the statement or expression node.
  > v2: Trailing same-line comments remain trailing trivia editable in raw source, not owned node comments.
- Comments inside lists and attribute sets attach to the containing element or nearest node.
  > v1: Comment block attached to the containing list or attribute row node.
  > v2: Comments inside lists and attribute sets attach to source elements or binding rows with valid comment anchors, or remain unowned trivia.
- Visual: attachment model with boundary handles; comments move with their node; orphan comments remain explicit.
- Visual: markdown preview toggle for long comment blocks; inline code highlighting for Nix snippets.

## Documentation conventions

### Nix language

> v1: Comment blocks attached to surrounding nodes with no special documentation schema.

> v2: Nix has no documentation comment schema, so comments are ordinary source trivia owned only by source-anchored syntax nodes.

- Nix has no built-in documentation comment syntax; all documentation is ordinary `#` or `/* */` comments.
- Convention: summarize options, functions, and modules in comments placed directly above declarations or attributes.

### Option documentation in modules

> v1: Leaf field panel fields for description, example, defaultText, and relatedPackages with markdown preview.

> v2: Option documentation fields are structured option metadata separate from comments, and `example` is an arbitrary Nix value rendered with Nix syntax.

- `lib.mkOption` exposes `description`, `example`, `defaultText`, and `relatedPackages` as first-class docs.
- Use those fields rather than comments for generated option reference pages.
- Visual: option description markdown preview; example highlighting and copy action.

### Tool annotation conventions

> v1: Comment blocks decorated with semantic annotation badges when a matching schema is loaded.

> v2: External comment annotation conventions are opt-in decorations loaded from a matching convention and are never Nix syntax or automatic schema.

- Some tools interpret structured comment annotations. Example: `@option` annotations used by settings generators; other tools use custom markers.
- These annotations are external conventions, not Nix language syntax.
- Visual: annotation badges on matching comments; schema validation only when the matching convention is known.

## Formatting and layout

### Required syntax layout

> v1: Edit engine emits minimal splices that preserve required delimiters and keyword grammar.

> v2: Edits preserve required keyword grammar and delimiters through minimal splices, with no implicit formatter or format-on-save.

- Attribute bindings end with `;`.
- List elements are separated by whitespace; commas are not list separators.
- Function call arguments are separated by whitespace; parenthesize compound arguments in lists and chained calls.
- `let` bindings end with `;`; body follows `in`.
- `with`, `assert`, `if`, `then`, `else` follow expression keyword grammar.
- Visual: formatter integration and on-save formatting; never insert commas into lists.

### Indentation

> v1: Raw text field and indented string preview protect evaluated whitespace from auto-indent.

> v2: Indented strings preserve exact source bytes and evaluated whitespace, with no automatic reindentation.

- Indented strings strip common leading whitespace at evaluation; editor indentation inside `''` affects evaluated text unless balanced.
- Visual: indented-string content guide and stripped-prefix preview; protect evaluated whitespace from auto-indent surprises.

### Conventional formatting

> v1: Optional formatter integration shows preview diff while edits remain minimal source splices.

> v2: Formatters run only as explicit actions with a preview diff that preserves or remaps comment trivia, with no format-on-save.

- Community formatters include `nixfmt`, `nixpkgs-fmt`, and `alejandra`; project config decides which one.
- Typical style: two-space indentation, one binding per line, attributes aligned, lists wrapped.
- Formatting must be semantics-preserving.
- Visual: format preview diff; format-on-save preference; project formatter detection from `treefmt` config or flake formatter output.

## Editor representation notes
- Preserve all comments through structured edits and formatter passes.
- Toggle between raw text and structured view without losing comment attachment.
- Do not treat comment annotations as Nix syntax unless a matching library definition is loaded.
- Warn on non-nesting block comments when nested markers are detected.
