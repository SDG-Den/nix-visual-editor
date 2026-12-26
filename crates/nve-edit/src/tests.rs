use crate::edits;
use nve_model::{
    DocumentModel, ModelNode, Span, CLASS_CONTAINER, CLASS_EXPRESSION, CLASS_FIELD_ROW,
    KIND_LITERAL_ATTRSET, KIND_VIRTUAL_CONTAINER,
};

fn span_of(source: &str, needle: &str) -> Span {
    let start = source.find(needle).expect("needle exists");
    Span::new(start, start + needle.len())
}

fn field(
    id: &str,
    source: &str,
    binding: &str,
    key: &str,
    value: &str,
    path: &[&str],
) -> ModelNode {
    ModelNode {
        id: id.to_string(),
        class: CLASS_FIELD_ROW.to_string(),
        kind: CLASS_FIELD_ROW.to_string(),
        name: path.last().map(|part| part.to_string()),
        attr_path: path.iter().map(|part| part.to_string()).collect(),
        parent: Some("root".to_string()),
        span: span_of(source, binding),
        key_span: Some(span_of(source, key)),
        value_span: Some(span_of(source, value)),
        value_text: Some(value.to_string()),
        editable: true,
        ..Default::default()
    }
}

fn container(
    id: &str,
    source: &str,
    value: &str,
    key: Option<&str>,
    path: &[&str],
    children: &[&str],
) -> ModelNode {
    let value_span = span_of(source, value);
    ModelNode {
        id: id.to_string(),
        class: CLASS_CONTAINER.to_string(),
        kind: KIND_LITERAL_ATTRSET.to_string(),
        name: path.last().map(|part| part.to_string()),
        attr_path: path.iter().map(|part| part.to_string()).collect(),
        parent: Some("root".to_string()),
        children: children.iter().map(|child| child.to_string()).collect(),
        span: value_span,
        key_span: key.map(|key| span_of(source, key)),
        value_span: Some(value_span),
        editable: true,
        ..Default::default()
    }
}

fn root_container(source: &str, children: &[&str]) -> ModelNode {
    let span = Span::new(0, source.len());
    ModelNode {
        id: "root".to_string(),
        class: CLASS_CONTAINER.to_string(),
        kind: KIND_LITERAL_ATTRSET.to_string(),
        attr_path: Vec::new(),
        children: children.iter().map(|child| child.to_string()).collect(),
        span,
        value_span: Some(span),
        editable: true,
        ..Default::default()
    }
}

fn model_with(nodes: Vec<ModelNode>) -> DocumentModel {
    DocumentModel {
        file: "test.nix".to_string(),
        root: "root".to_string(),
        nodes,
        ..Default::default()
    }
}

#[test]
fn edit_field_replaces_only_value_span() {
    let source = "{\n  a = 1;\n  b = \"old\";\n}\n";
    let root = root_container(source, &["a", "b"]);
    let a = field("a", source, "a = 1;", "a", "1", &["a"]);
    let b = field("b", source, "b = \"old\";", "b", "\"old\"", &["b"]);
    let model = model_with(vec![root, a, b]);
    let updated = edits::edit_field(source, &model, "b", "\"new\"").unwrap();
    assert_eq!(updated, "{\n  a = 1;\n  b = \"new\";\n}\n");
    assert!(edits::edit_field(source, &model, "b", "   ").is_err());
    assert!(edits::edit_field(source, &model, "root", "x").is_err());
}

#[test]
fn add_field_handles_multiline_and_inline_containers() {
    let source = "{\n  a = 1;\n}\n";
    let root = root_container(source, &["a"]);
    let a = field("a", source, "a = 1;", "a", "1", &["a"]);
    let model = model_with(vec![root, a]);
    let updated = edits::add_field(source, &model, "root", "c", "3").unwrap();
    assert_eq!(updated, "{\n  a = 1;\n  c = 3;\n}\n");
    assert!(edits::add_field(source, &model, "root", "a", "2").is_err());
    assert!(edits::add_field(source, &model, "root", "a b", "2").is_err());
    assert!(edits::add_field(source, &model, "root", "a.${x}", "2").is_err());

    let inline = "{ a = 1; }";
    let root = root_container(inline, &["a"]);
    let a = field("a", inline, "a = 1;", "a", "1", &["a"]);
    let model = model_with(vec![root, a]);
    let updated = edits::add_field(inline, &model, "root", "b", "2").unwrap();
    assert_eq!(updated, "{ a = 1; b = 2; }");

    let empty = "{}";
    let root = root_container(empty, &[]);
    let model = model_with(vec![root]);
    let updated = edits::add_field(empty, &model, "root", "a", "1").unwrap();
    assert_eq!(updated, "{ a = 1; }");
}

#[test]
fn delete_field_removes_own_line_and_comments_or_inline_span() {
    let source = "{\n  # keep? no\n  a = 1;\n  b = 2;\n}\n";
    let root = root_container(source, &["a", "b"]);
    let mut a = field("a", source, "a = 1;", "a", "1", &["a"]);
    a.comments = vec!["# keep? no".to_string()];
    a.comment_block_span = Some(Span::new(
        source.find("# keep? no").unwrap(),
        source.find("# keep? no").unwrap() + "# keep? no".len(),
    ));
    let b = field("b", source, "b = 2;", "b", "2", &["b"]);
    let model = model_with(vec![root, a, b]);
    let updated = edits::delete_field(source, &model, "a", true).unwrap();
    assert_eq!(updated, "{\n  b = 2;\n}\n");

    let inline = "{ a = 1; b = 2; }";
    let root = root_container(inline, &["a", "b"]);
    let a = field("a", inline, "a = 1;", "a", "1", &["a"]);
    let b = field("b", inline, "b = 2;", "b", "2", &["b"]);
    let model = model_with(vec![root, a, b]);
    let updated = edits::delete_field(inline, &model, "a", false).unwrap();
    assert_eq!(updated, "{ b = 2; }");
}

#[test]
fn rename_field_replaces_dotted_key_and_checks_duplicates() {
    let source = "{\n  a.b = 1;\n  c = 2;\n}\n";
    let root = root_container(source, &["a", "c"]);
    let ab = field("ab", source, "a.b = 1;", "a.b", "1", &["a", "b"]);
    let c = field("c", source, "c = 2;", "c", "2", &["c"]);
    let model = model_with(vec![root, ab, c]);
    let updated = edits::rename_field(source, &model, "ab", "x.y").unwrap();
    assert_eq!(updated, "{\n  x.y = 1;\n  c = 2;\n}\n");
    assert!(edits::rename_field(source, &model, "ab", "c").is_err());
    assert!(edits::rename_field(source, &model, "ab", "bad name").is_err());
}

#[test]
fn list_operations_preserve_layout() {
    let source = "[\n  a\n  # keep with b\n  b\n]\n";
    let list_span = Span::new(0, source.len());
    let a_span = span_of(source, "a");
    let b_span = {
        let start = source.rfind('b').unwrap();
        Span::new(start, start + 1)
    };
    let list = ModelNode {
        id: "list".to_string(),
        class: CLASS_EXPRESSION.to_string(),
        kind: "list".to_string(),
        span: list_span,
        children: vec!["a".to_string(), "b".to_string()],
        ..Default::default()
    };
    let item_a = ModelNode {
        id: "a".to_string(),
        class: CLASS_EXPRESSION.to_string(),
        kind: "ident".to_string(),
        span: a_span,
        parent: Some("list".to_string()),
        ..Default::default()
    };
    let mut item_b = ModelNode {
        id: "b".to_string(),
        class: CLASS_EXPRESSION.to_string(),
        kind: "ident".to_string(),
        span: b_span,
        parent: Some("list".to_string()),
        ..Default::default()
    };
    item_b.comment_block_span = Some(span_of(source, "# keep with b"));
    item_b.comments = vec!["# keep with b".to_string()];
    let model = model_with(vec![list, item_a, item_b]);

    let added = edits::add_list_item(source, &model, "list", "c").unwrap();
    assert_eq!(added, "[\n  a\n  # keep with b\n  b\n  c\n]\n");

    let removed = edits::remove_list_item(source, &model, "b").unwrap();
    assert_eq!(removed, "[\n  a\n]\n");

    let reordered = edits::reorder_list_item(source, &model, "list", 0, 1).unwrap();
    assert_eq!(reordered, "[\n  # keep with b\n  b\n  a\n]\n");

    let inline = "[a b]";
    let inline_list = ModelNode {
        id: "list".to_string(),
        class: CLASS_EXPRESSION.to_string(),
        kind: "list".to_string(),
        span: Span::new(0, inline.len()),
        children: vec!["a".to_string(), "b".to_string()],
        ..Default::default()
    };
    let inline_a = ModelNode {
        id: "a".to_string(),
        class: CLASS_EXPRESSION.to_string(),
        kind: "ident".to_string(),
        span: Span::new(1, 2),
        parent: Some("list".to_string()),
        ..Default::default()
    };
    let inline_b = ModelNode {
        id: "b".to_string(),
        class: CLASS_EXPRESSION.to_string(),
        kind: "ident".to_string(),
        span: Span::new(3, 4),
        parent: Some("list".to_string()),
        ..Default::default()
    };
    let inline_model = model_with(vec![inline_list, inline_a, inline_b]);
    let reordered = edits::reorder_list_item(inline, &inline_model, "list", 0, 1).unwrap();
    assert_eq!(reordered, "[b a]");
    assert_eq!(
        edits::add_list_item(inline, &inline_model, "list", "c").unwrap(),
        "[a b c]"
    );
}

#[test]
fn comment_lifecycle_uses_node_indent_and_anchor() {
    let source = "{\n  a = 1;\n  b = 2;\n}\n";
    let mut root = root_container(source, &["a", "b"]);
    root.comment_anchor = None;
    let mut a = field("a", source, "a = 1;", "a", "1", &["a"]);
    let anchor_offset = source.find("  a = 1;").unwrap();
    a.comment_anchor = Some(Span::new(anchor_offset, anchor_offset));
    let b = field("b", source, "b = 2;", "b", "2", &["b"]);
    let model = model_with(vec![root, a, b]);

    let with_comment = edits::set_comment(source, &model, "a", "hello\n# world").unwrap();
    assert_eq!(
        with_comment,
        "{\n  # hello\n  # world\n  a = 1;\n  b = 2;\n}\n"
    );

    let block_start = with_comment.find("  # hello").unwrap();
    let block_end = with_comment.find("  a = 1;").unwrap();
    let mut root2 = root_container(&with_comment, &["a", "b"]);
    root2.comment_anchor = None;
    let mut a2 = field("a", &with_comment, "a = 1;", "a", "1", &["a"]);
    a2.comments = vec!["# hello".to_string(), "# world".to_string()];
    a2.comment_block_span = Some(Span::new(block_start, block_end));
    a2.comment_anchor = Some(Span::new(block_end, block_end));
    let b2 = field("b", &with_comment, "b = 2;", "b", "2", &["b"]);
    let model2 = model_with(vec![root2, a2, b2]);
    let appended = edits::add_comment(&with_comment, &model2, "a", "more").unwrap();
    assert_eq!(
        appended,
        "{\n  # hello\n  # world\n  # more\n  a = 1;\n  b = 2;\n}\n"
    );
    let deleted = edits::delete_comment(&with_comment, &model2, "a").unwrap();
    assert_eq!(deleted, "{\n  a = 1;\n  b = 2;\n}\n");
    assert!(edits::delete_comment(source, &model, "a").is_err());
    let virtual_node = ModelNode {
        id: "v".to_string(),
        class: CLASS_CONTAINER.to_string(),
        kind: KIND_VIRTUAL_CONTAINER.to_string(),
        comment_anchor: Some(Span::new(anchor_offset, anchor_offset)),
        ..Default::default()
    };
    let model3 = model_with(vec![virtual_node]);
    assert!(edits::set_comment(source, &model3, "v", "x").is_err());
}

#[test]
fn conversions_flat_nested_round_trip() {
    let flat_source = "{\n  a.b.c = 1;\n}\n";
    let root = root_container(flat_source, &["field"]);
    let field_node = field(
        "field",
        flat_source,
        "a.b.c = 1;",
        "a.b.c",
        "1",
        &["a", "b", "c"],
    );
    let model = model_with(vec![root, field_node]);
    let nested = edits::convert_flat_to_nested(flat_source, &model, "field").unwrap();
    assert_eq!(
        nested,
        "{\n  a = {\n    b = {\n      c = 1;\n    };\n  };\n}\n"
    );

    let root2 = root_container(&nested, &["foo"]);
    let mut foo = container(
        "foo",
        &nested,
        "{\n    b = {\n      c = 1;\n    };\n  }",
        Some("a"),
        &["a"],
        &["b"],
    );
    foo.span = Span::new(
        nested.find("{\n    b").unwrap(),
        nested.find("    };\n  }").unwrap() + "    };\n  }".len(),
    );
    foo.value_span = Some(foo.span);
    let child_container = container(
        "b",
        &nested,
        "{\n      c = 1;\n    }",
        Some("b"),
        &["a", "b"],
        &["c"],
    );
    let child_field = field("c", &nested, "c = 1;", "c", "1", &["a", "b", "c"]);
    let model2 = model_with(vec![root2, foo, child_container, child_field]);
    let flattened = edits::convert_nested_to_flat(&nested, &model2, "foo").unwrap();
    assert_eq!(flattened, "{\n  a.b.c = 1;\n}\n");

    let nested_with_comments = "{\n  foo = {\n    # field comment\n    a = 1;\n    bar = {\n      b = 2;\n    };\n  };\n}\n";
    let root = root_container(nested_with_comments, &["foo"]);
    let foo = container(
        "foo",
        nested_with_comments,
        "{\n    # field comment\n    a = 1;\n    bar = {\n      b = 2;\n    };\n  }",
        Some("foo"),
        &["foo"],
        &["a", "bar"],
    );
    let mut a = field("a", nested_with_comments, "a = 1;", "a", "1", &["foo", "a"]);
    let comment_span = span_of(nested_with_comments, "# field comment");
    a.comments = vec!["# field comment".to_string()];
    a.comment_block_span = Some(comment_span);
    let bar = container(
        "bar",
        nested_with_comments,
        "{\n      b = 2;\n    }",
        Some("bar"),
        &["foo", "bar"],
        &["b"],
    );
    let b = field(
        "b",
        nested_with_comments,
        "b = 2;",
        "b",
        "2",
        &["foo", "bar", "b"],
    );
    let model = model_with(vec![root, foo, a, bar, b]);
    let flattened = edits::convert_nested_to_flat(nested_with_comments, &model, "foo").unwrap();
    assert_eq!(
        flattened,
        "{\n  # field comment\n  foo.a = 1;\n  foo.bar.b = 2;\n}\n"
    );
}
