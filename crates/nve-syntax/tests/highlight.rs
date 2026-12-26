use nve_syntax::{highlight_ranges, HighlightKind, HighlightRange};

fn ranges_of(source: &str, kind: HighlightKind) -> Vec<&str> {
    highlight_ranges(source)
        .into_iter()
        .filter(|range| range.kind == kind)
        .map(|range| &source[range.start..range.end])
        .collect()
}

fn validate_ranges(source: &str, ranges: &[HighlightRange]) {
    let mut cursor = 0usize;
    for range in ranges {
        assert!(
            range.start < range.end,
            "empty or inverted range {:?} in {source:?}",
            range
        );
        assert!(
            range.end <= source.len(),
            "range {:?} exceeds source length {} in {source:?}",
            range,
            source.len()
        );
        assert!(
            source.is_char_boundary(range.start),
            "range start {:?} is not a char boundary in {source:?}",
            range
        );
        assert!(
            source.is_char_boundary(range.end),
            "range end {:?} is not a char boundary in {source:?}",
            range
        );
        assert!(
            range.start >= cursor,
            "ranges are unsorted or overlapping at {:?} in {source:?}",
            range
        );
        cursor = range.end;
    }
}

#[test]
fn highlights_line_and_block_comments() {
    let source = "# line comment\n{ /* block start\n  still block */ a = 1; } # trailing\n";
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    assert_eq!(
        ranges_of(source, HighlightKind::Comment),
        vec![
            "# line comment",
            "/* block start\n  still block */",
            "# trailing"
        ]
    );
    assert_eq!(ranges_of(source, HighlightKind::Attribute), vec!["a"]);
    assert_eq!(ranges_of(source, HighlightKind::Number), vec!["1"]);
}

#[test]
fn highlights_strings_with_escapes_and_interpolation() {
    let source = r#"{ s = "a\nb ${if flag then "x" else "y"} let in"; t = ''a${name}b''; }"#;
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    assert_eq!(ranges_of(source, HighlightKind::StringEscape), vec!["\\n"]);
    assert_eq!(
        ranges_of(source, HighlightKind::Interpolation),
        vec!["${", "}", "${", "}"]
    );
    assert_eq!(
        ranges_of(source, HighlightKind::Keyword),
        vec!["if", "then", "else"]
    );
    assert_eq!(
        ranges_of(source, HighlightKind::Identifier),
        vec!["flag", "name"]
    );
    assert!(ranges_of(source, HighlightKind::String).contains(&" let in"));
    assert!(ranges_of(source, HighlightKind::String).contains(&"b "));
}

#[test]
fn highlights_indented_string_escapes_and_interpolation() {
    let source = r#"{ s = ''x''\ty'''z ${name}''; }"#;
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    let escapes = ranges_of(source, HighlightKind::StringEscape);
    assert!(escapes.contains(&r#"''\t"#));
    assert!(escapes.contains(&"'''"));
    assert_eq!(
        ranges_of(source, HighlightKind::Interpolation),
        vec!["${", "}"]
    );
    assert_eq!(ranges_of(source, HighlightKind::Identifier), vec!["name"]);
}

#[test]
fn highlights_paths_uris_and_path_interpolation() {
    let source = r#"{ p = ./foo/bar; q = /abs/${name}/rest; s = <nixpkgs>; u = https://example.com/a?b=c; }"#;
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    let paths = ranges_of(source, HighlightKind::Path);
    assert!(paths.contains(&"./foo/bar"));
    assert!(paths.contains(&"/abs/"));
    assert!(paths.contains(&"/rest"));
    assert!(paths.contains(&"<nixpkgs>"));
    assert_eq!(
        ranges_of(source, HighlightKind::Uri),
        vec!["https://example.com/a?b=c"]
    );
    assert_eq!(
        ranges_of(source, HighlightKind::Interpolation),
        vec!["${", "}"]
    );
    assert_eq!(ranges_of(source, HighlightKind::Identifier), vec!["name"]);
}

#[test]
fn highlights_numbers() {
    let source = "{ a = 1; b = 2.5; c = 1.5e10; d = .5; e = -3; }";
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    assert_eq!(
        ranges_of(source, HighlightKind::Number),
        vec!["1", "2.5", "1.5e10", ".5", "3"]
    );
    assert!(ranges_of(source, HighlightKind::Operator).contains(&"-"));
}

#[test]
fn highlights_keywords_and_constants() {
    let source = r#"let y = 1; x = if true then rec { a = false; inherit y; } else null;
in assert x == null || true; with { b = 1; }; x.a or null"#;
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    assert_eq!(
        ranges_of(source, HighlightKind::Keyword),
        vec!["let", "if", "then", "rec", "inherit", "else", "in", "assert", "with", "or"]
    );
    assert_eq!(
        ranges_of(source, HighlightKind::Constant),
        vec!["true", "false", "null", "null", "true", "null"]
    );
    assert!(!ranges_of(source, HighlightKind::Identifier).contains(&"true"));
    assert!(!ranges_of(source, HighlightKind::Identifier).contains(&"false"));
    assert!(!ranges_of(source, HighlightKind::Identifier).contains(&"null"));
}

#[test]
fn highlights_identifiers_and_attributes() {
    let source = "{ foo = bar; baz.qux = foo; inherit foo; sel = x.foo; }";
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    assert_eq!(
        ranges_of(source, HighlightKind::Attribute),
        vec!["foo", "baz", "qux", "foo", "sel", "foo"]
    );
    assert_eq!(
        ranges_of(source, HighlightKind::Identifier),
        vec!["bar", "foo", "x"]
    );
}

#[test]
fn highlights_operators_and_punctuation_separately() {
    let source = "{ a = (1 + 2) * 3; b = !false && a == 1 || a != 2; c = [ 1 ] ++ [ 2 ]; d = { } // { }; e = a ? b; f = a -> b; g = a <= b; h = a.b; }";
    let ranges = highlight_ranges(source);
    validate_ranges(source, &ranges);
    assert_eq!(
        ranges_of(source, HighlightKind::Operator),
        vec![
            "=", "+", "*", "=", "!", "&&", "==", "||", "!=", "=", "++", "=", "//", "=", "?", "=",
            "->", "=", "<=", "="
        ]
    );
    let punctuation = ranges_of(source, HighlightKind::Punctuation);
    assert!(punctuation.contains(&"{"));
    assert!(punctuation.contains(&"}"));
    assert!(punctuation.contains(&"("));
    assert!(punctuation.contains(&")"));
    assert!(punctuation.contains(&"["));
    assert!(punctuation.contains(&"]"));
    assert!(punctuation.contains(&";"));
    assert!(punctuation.contains(&"."));
}

#[test]
fn malformed_input_is_safe_and_bounded() {
    let inputs = [
        "",
        "{ a = ",
        "let x = in x",
        "\"unterminated",
        "''unterminated",
        "/* unclosed comment",
        "{ ${ = ; }",
        "if then else",
        "a +",
        "\\",
    ];
    for source in inputs {
        let ranges = highlight_ranges(source);
        validate_ranges(source, &ranges);
    }
    assert_eq!(
        ranges_of("/* unclosed comment", HighlightKind::Comment),
        vec!["/* unclosed comment"]
    );
    assert!(ranges_of("\"unterminated", HighlightKind::String).contains(&"unterminated"));
}

#[test]
fn ranges_are_sorted_non_overlapping_and_bounded() {
    let sources = [
        "",
        "{}",
        "let café = \"héllo ${naïve} 😀\"; in café # comentário\n",
        "/* café */ { a = ./päth; b = ''ünicode ${x}''; }",
        "let a = { b.c = [ 1 2.5 ]; }; in a.b.c",
    ];
    for source in sources {
        let ranges = highlight_ranges(source);
        validate_ranges(source, &ranges);
        let mut previous_end = 0usize;
        for range in &ranges {
            assert!(range.start >= previous_end);
            previous_end = range.end;
        }
    }
}
