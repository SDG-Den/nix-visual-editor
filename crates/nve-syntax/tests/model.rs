use nve_model::{
    Span, CLASS_CONTAINER, CLASS_EXPRESSION, CLASS_FIELD_ROW, KIND_LITERAL_ATTRSET,
    KIND_VIRTUAL_CONTAINER,
};
use nve_syntax::{content_hash, leading_comment_block, line_end, line_start, parse_document};

fn field<'a>(model: &'a nve_model::DocumentModel, path: &[&str]) -> &'a nve_model::ModelNode {
    let mut found = model.fields_by_path(path);
    assert_eq!(found.len(), 1, "expected one field at {path:?}");
    found.remove(0)
}

fn container<'a>(
    model: &'a nve_model::DocumentModel,
    path: &[&str],
    kind: Option<&str>,
) -> &'a nve_model::ModelNode {
    let mut found = model.containers_by_path(path, kind);
    assert_eq!(found.len(), 1, "expected one container at {path:?}");
    found.remove(0)
}

#[test]
fn lossless_round_trip_and_helpers() {
    let source = "# header\n{ a = 1; }\n";
    let model = parse_document("sample.nix", source);
    assert_eq!(model.source, source);
    assert_eq!(model.hash, content_hash(source));
    assert_eq!(model.root, "root");
    assert_eq!(model.file, "sample.nix");
    assert_eq!(line_start(source, source.find('{').unwrap()), 9);
    assert_eq!(line_end(source, 9), source.rfind('\n').unwrap());
}

#[test]
fn malformed_input_never_panics_and_has_diagnostics() {
    let inputs = [
        "{ a = ",
        "let x = in x",
        "\"unterminated",
        "''unterminated",
        "/* unclosed comment",
        "{ ${ = ; }",
        "if then else",
        "",
    ];
    for source in inputs {
        let model = parse_document("broken.nix", source);
        assert_eq!(model.source, source);
        assert_eq!(model.root, "root");
        assert!(model.node("root").is_some());
        let _ = leading_comment_block(source, source.len());
    }
    assert!(!parse_document("broken.nix", "{ a = ")
        .diagnostics
        .is_empty());
    assert!(!parse_document("broken.nix", "let x = in x")
        .diagnostics
        .is_empty());
}

#[test]
fn literal_attrset_containers_and_flat_attrpath_virtual_containers() {
    let source = r#"{
  a = {
    b = 1;
  };
  c.d = 2;
  c.e.f = {
    g = 3;
  };
}
"#;
    let model = parse_document("test.nix", source);
    let root = model.root_node().unwrap();
    assert_eq!(root.id, "root");
    assert_eq!(root.class, CLASS_CONTAINER);
    assert_eq!(root.kind, KIND_LITERAL_ATTRSET);
    assert!(root.attr_path.is_empty());
    assert_eq!(root.is_leaf, Some(false));

    let a = container(&model, &["a"], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(a.id, "c:a");
    assert_eq!(a.parent.as_deref(), Some("root"));
    assert_eq!(a.name.as_deref(), Some("a"));
    assert_eq!(a.is_leaf, Some(true));
    assert_eq!(a.descriptor.value_kind.as_deref(), Some("attrset"));
    assert_eq!(
        a.descriptor.source_form.as_deref(),
        Some("attrset_container")
    );
    assert_eq!(
        a.descriptor.structural_role.as_deref(),
        Some("child_container")
    );

    let b = field(&model, &["a", "b"]);
    assert_eq!(b.id, "f:a.b");
    assert_eq!(b.parent.as_deref(), Some("c:a"));
    assert_eq!(b.value_text.as_deref(), Some("1"));
    assert_eq!(b.descriptor.value_kind.as_deref(), Some("int"));
    assert_eq!(b.descriptor.structural_role.as_deref(), Some("leaf_field"));
    assert!(b
        .children
        .iter()
        .any(|id| model.node(id).unwrap().kind == "int"));

    let c = container(&model, &["c"], Some(KIND_VIRTUAL_CONTAINER));
    assert_eq!(c.id, "v:c");
    assert_eq!(c.parent.as_deref(), Some("root"));
    assert_eq!(c.is_leaf, Some(false));
    assert!(!c.editable);
    assert!(c.comments.is_empty());
    assert!(c.comment_anchor.is_none());

    let cd = field(&model, &["c", "d"]);
    assert_eq!(cd.id, "f:c.d");
    assert_eq!(cd.parent.as_deref(), Some("v:c"));

    let ce = container(&model, &["c", "e"], Some(KIND_VIRTUAL_CONTAINER));
    assert_eq!(ce.id, "v:c.e");
    assert_eq!(ce.parent.as_deref(), Some("v:c"));
    assert_eq!(ce.is_leaf, Some(false));

    let cef = container(&model, &["c", "e", "f"], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(cef.id, "c:c.e.f");
    assert_eq!(cef.parent.as_deref(), Some("v:c.e"));
    assert_eq!(cef.is_leaf, Some(true));
    assert_eq!(cef.name.as_deref(), Some("f"));
    assert!(cef.key_span.is_some());
    assert!(cef.value_span.is_some());

    let g = field(&model, &["c", "e", "f", "g"]);
    assert_eq!(g.value_text.as_deref(), Some("3"));

    // Compound virtual spans cover all member bindings.
    assert!(c.span.start <= cd.span.start);
    assert!(c.span.end >= cef.value_span.unwrap().end);
    assert_eq!(root.children[0], "c:a");
    assert_eq!(root.children[1], "v:c");
}

#[test]
fn outputs_function_body_container_and_virtual_output_bindings() {
    let source = r#"{
  outputs = { self, nixpkgs, ... }: {
    packages.x86_64-linux.default = "pkg";
  };
}
"#;
    let model = parse_document("flake.nix", source);
    let outputs = field(&model, &["outputs"]);
    assert_eq!(outputs.class, CLASS_FIELD_ROW);
    assert_eq!(outputs.descriptor.value_kind.as_deref(), Some("function"));
    assert!(outputs.editable);

    let function_id = outputs
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "function")
        .unwrap();
    assert_eq!(function_id.class, CLASS_EXPRESSION);
    assert_eq!(function_id.params, vec!["self", "nixpkgs", "..."]);
    assert_eq!(function_id.scope_id.as_deref(), Some("s0"));
    assert!(!function_id.tags.iter().any(|tag| tag == "module_form"));

    let param_scope = model
        .scopes
        .iter()
        .find(|scope| scope.owner.as_deref() == Some(function_id.id.as_str()))
        .unwrap();
    assert_eq!(param_scope.parent.as_deref(), Some("s0"));
    assert!(param_scope.open);
    let self_binding = param_scope
        .bindings
        .iter()
        .find(|binding| binding.name == "self")
        .unwrap();
    assert_eq!(self_binding.kind, "lambda_param");

    let body = container(&model, &["outputs"], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(body.parent.as_deref(), Some(function_id.id.as_str()));
    assert_eq!(body.scope_id.as_deref(), Some(param_scope.id.as_str()));
    assert_eq!(body.is_leaf, Some(false));

    let packages = container(
        &model,
        &["outputs", "packages"],
        Some(KIND_VIRTUAL_CONTAINER),
    );
    assert_eq!(packages.id, "v:outputs.packages");
    let system_container = container(
        &model,
        &["outputs", "packages", "x86_64-linux"],
        Some(KIND_VIRTUAL_CONTAINER),
    );
    assert_eq!(
        system_container.parent.as_deref(),
        Some("v:outputs.packages")
    );
    assert_eq!(system_container.is_leaf, Some(true));

    let default = field(&model, &["outputs", "packages", "x86_64-linux", "default"]);
    assert_eq!(default.value_text.as_deref(), Some("\"pkg\""));
    assert_eq!(default.descriptor.value_kind.as_deref(), Some("string"));
    assert_eq!(
        default.descriptor.source_form.as_deref(),
        Some("quoted_string")
    );
}

#[test]
fn module_form_and_call_argument_containers() {
    let source = r#"{ config, lib, pkgs, ... }:
{
  options.test = lib.mkOption {
    type = lib.types.package;
  };
  config = lib.mkIf config.enable {
    environment.systemPackages = [ pkgs.hello ];
  };
}
"#;
    let model = parse_document("module.nix", source);
    let root = model.root_node().unwrap();
    assert_eq!(root.class, CLASS_EXPRESSION);
    assert_eq!(root.kind, "function");
    assert!(root.tags.iter().any(|tag| tag == "module_form"));
    assert_eq!(root.params, vec!["config", "lib", "pkgs", "..."]);
    assert_eq!(root.scope_id.as_deref(), Some("s0"));

    let param_scope = model
        .scopes
        .iter()
        .find(|scope| scope.owner.as_deref() == Some("root"))
        .unwrap();
    assert_eq!(param_scope.parent.as_deref(), Some("s0"));
    for name in ["config", "lib", "pkgs"] {
        let binding = param_scope
            .bindings
            .iter()
            .find(|binding| binding.name == name)
            .unwrap();
        assert_eq!(binding.kind, "module_arg");
    }

    let body = container(&model, &[], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(body.parent.as_deref(), Some("root"));
    assert_eq!(body.scope_id.as_deref(), Some(param_scope.id.as_str()));

    let option_row = field(&model, &["options", "test"]);
    let call = option_row
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "call")
        .unwrap();
    assert_eq!(call.callee.as_deref(), Some("lib.mkOption"));
    let arg0 = container(
        &model,
        &["options", "test", "arg0"],
        Some(KIND_LITERAL_ATTRSET),
    );
    assert_eq!(arg0.name.as_deref(), Some("arg0"));
    assert_eq!(arg0.parent.as_deref(), Some(call.id.as_str()));
    let option_type = field(&model, &["options", "test", "arg0", "type"]);
    assert_eq!(option_type.value_text.as_deref(), Some("lib.types.package"));

    let config_row = field(&model, &["config"]);
    let mk_if_call = config_row
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "call")
        .unwrap();
    assert_eq!(mk_if_call.callee.as_deref(), Some("lib.mkIf"));
    let mk_if_arg1 = container(&model, &["config", "arg1"], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(mk_if_arg1.name.as_deref(), Some("arg1"));
    assert_eq!(mk_if_arg1.parent.as_deref(), Some(mk_if_call.id.as_str()));
    let packages = field(&model, &["config", "arg1", "environment", "systemPackages"]);
    assert_eq!(packages.descriptor.value_kind.as_deref(), Some("list"));
}

#[test]
fn lists_comments_scopes_dynamic_inherit_and_bools() {
    let source = r#"{
  # first
  # second
  a = 1; # trailing
  /* block
     comment */
  b = {
    c = 2;
  };
  # list comment
  items = [
    # item comment
    { x = 1; }
    2
  ];
  inherit q r;
  inherit (src) c;
  ${name} = 1;
  "dyn-${x}" = 2;
  recSet = rec { r = 1; s = r; };
  withSet = with pkgs; [ hello ];
  letSet = let x = 1; in x;
  flag = true;
}
"#;
    let model = parse_document("features.nix", source);
    let root = model.root_node().unwrap();
    assert_eq!(root.class, CLASS_CONTAINER);
    assert!(root.is_leaf == Some(false));

    // Leading comments and trailing comments.
    let a = field(&model, &["a"]);
    assert_eq!(a.comments, vec!["# first", "# second"]);
    let anchor = a.comment_anchor.unwrap();
    assert_eq!(anchor.start, anchor.end);
    assert_eq!(
        anchor.start,
        line_start(source, source.find("a = 1").unwrap())
    );
    assert!(a.comment_block_span.is_some());
    assert!(!a.comments.iter().any(|line| line.contains("trailing")));
    assert_eq!(a.value_text.as_deref(), Some("1"));

    let bc = container(&model, &["b"], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(bc.comments, vec!["/* block", "comment */"]);
    assert_eq!(
        bc.comment_anchor.unwrap().start,
        line_start(source, source.find("b = {").unwrap())
    );
    assert!(bc.children.contains(&"f:b.c".to_string()));
    assert_eq!(field(&model, &["b", "c"]).value_text.as_deref(), Some("2"));

    // List node and item container.
    let items = field(&model, &["items"]);
    assert_eq!(items.descriptor.value_kind.as_deref(), Some("list"));
    assert_eq!(
        items.descriptor.source_form.as_deref(),
        Some("list_literal")
    );
    assert_eq!(
        items.descriptor.structural_role.as_deref(),
        Some("list_field")
    );
    assert_eq!(items.descriptor.ordering.as_deref(), Some("ordered"));
    let list_node = items
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "list")
        .unwrap();
    assert!(source[list_node.span.start..list_node.span.end].starts_with('['));
    assert!(source[list_node.span.start..list_node.span.end].ends_with(']'));
    let item0 = container(&model, &["items", "item0"], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(item0.name.as_deref(), Some("item0"));
    assert_eq!(item0.parent.as_deref(), Some(list_node.id.as_str()));
    assert_eq!(item0.comments, vec!["# item comment"]);
    assert_eq!(
        field(&model, &["items", "item0", "x"])
            .value_text
            .as_deref(),
        Some("1")
    );

    // Inherit rows.
    let inherit_rows: Vec<_> = model
        .nodes
        .iter()
        .filter(|node| node.kind == "inherit_row")
        .collect();
    assert_eq!(inherit_rows.len(), 3);
    assert!(inherit_rows.iter().all(|row| !row.editable));
    assert!(inherit_rows.iter().all(|row| row.descriptor.read_only));
    assert!(inherit_rows
        .iter()
        .all(|row| row.value_text.as_deref().unwrap().contains("inherit")));
    assert!(inherit_rows
        .iter()
        .any(|row| row.attr_path == vec!["q".to_string()]));
    assert!(inherit_rows
        .iter()
        .any(|row| row.attr_path == vec!["c".to_string()]));

    // Dynamic rows.
    let dynamic_rows: Vec<_> = model.nodes.iter().filter(|node| node.is_dynamic).collect();
    assert_eq!(dynamic_rows.len(), 2);
    assert!(dynamic_rows.iter().all(|row| !row.editable));
    assert!(dynamic_rows
        .iter()
        .any(|row| row.attr_path.iter().any(|segment| segment == "${name}")));
    assert!(dynamic_rows.iter().any(|row| row
        .attr_path
        .iter()
        .any(|segment| segment.contains("\"dyn-${x}\""))));

    // Scopes: rec, with, let, lambda.
    let rec_container = container(&model, &["recSet"], Some(KIND_LITERAL_ATTRSET));
    let rec_scope = model
        .scopes
        .iter()
        .find(|scope| scope.owner.as_deref() == Some(rec_container.id.as_str()))
        .unwrap();
    assert!(rec_scope
        .bindings
        .iter()
        .any(|b| b.name == "r" && b.kind == "rec"));
    assert!(rec_scope
        .bindings
        .iter()
        .any(|b| b.name == "s" && b.kind == "rec"));
    let rec_row = field(&model, &["recSet", "r"]);
    assert_eq!(rec_row.scope_id.as_deref(), Some(rec_scope.id.as_str()));

    let with_node = model.nodes.iter().find(|node| node.kind == "with").unwrap();
    let with_scope = model
        .scopes
        .iter()
        .find(|scope| scope.owner.as_deref() == Some(with_node.id.as_str()))
        .unwrap();
    assert!(with_scope.open);
    assert_eq!(with_scope.detail.as_deref(), Some("pkgs"));
    let star = with_scope
        .bindings
        .iter()
        .find(|binding| binding.name == "*")
        .unwrap();
    assert_eq!(star.detail.as_deref(), Some("pkgs"));

    let let_node = model.nodes.iter().find(|node| node.kind == "let").unwrap();
    let let_scope = model
        .scopes
        .iter()
        .find(|scope| scope.owner.as_deref() == Some(let_node.id.as_str()))
        .unwrap();
    assert!(let_scope
        .bindings
        .iter()
        .any(|binding| binding.name == "x" && binding.kind == "let"));

    // Root globals and parent scope links.
    let root_scope = &model.scopes[0];
    assert_eq!(root_scope.id, "s0");
    for name in [
        "builtins",
        "import",
        "abort",
        "baseNameOf",
        "dirOf",
        "fetchTarball",
        "fetchGit",
        "fetchTree",
        "fromTOML",
        "isNull",
        "map",
        "placeholder",
        "removeAttrs",
        "throw",
        "toString",
        "true",
        "false",
        "null",
    ] {
        assert!(root_scope
            .bindings
            .iter()
            .any(|binding| binding.name == name && binding.kind == "global"));
    }
    assert!(model.nodes.iter().all(|node| node.scope_id.is_some()));

    // Boolean descriptor.
    let flag = field(&model, &["flag"]);
    assert_eq!(flag.descriptor.value_kind.as_deref(), Some("bool"));
    assert_eq!(flag.descriptor.source_form.as_deref(), Some("literal_bool"));
    assert_eq!(
        flag.descriptor.selection_policy.as_deref(),
        Some("closed_enum")
    );
    let choices: Vec<String> = flag
        .descriptor
        .choices
        .iter()
        .map(|choice| choice.value.clone())
        .collect();
    assert_eq!(choices, vec!["true", "false"]);
}

#[test]
fn descriptors_for_hashes_paths_type_and_description() {
    let source = r#"{
  apps.x86_64-linux.default.type = "app";
  apps.x86_64-linux.default.description = "desc";
  flake = {
    rev = "abc";
    narHash = "sha256-x";
    url = "github:a/b";
    ref = "main";
    follows = "nixpkgs";
  };
  path = ./foo.nix;
}
"#;
    let model = parse_document("flake.nix", source);
    let app_type = field(&model, &["apps", "x86_64-linux", "default", "type"]);
    assert_eq!(app_type.descriptor.value_kind.as_deref(), Some("enum"));
    assert_eq!(
        app_type.descriptor.source_form.as_deref(),
        Some("quoted_string")
    );
    assert_eq!(
        app_type.descriptor.selection_policy.as_deref(),
        Some("closed_enum")
    );
    assert_eq!(app_type.descriptor.choices.len(), 1);
    assert_eq!(app_type.descriptor.choices[0].value, "app");

    let description = field(&model, &["apps", "x86_64-linux", "default", "description"]);
    assert_eq!(description.descriptor.value_kind.as_deref(), Some("string"));
    assert_eq!(
        description.descriptor.selection_policy.as_deref(),
        Some("raw_text")
    );

    for key in ["rev", "narHash"] {
        let row = field(&model, &["flake", key]);
        assert_eq!(row.descriptor.value_kind.as_deref(), Some("hash"));
    }
    for key in ["url", "ref", "follows"] {
        let row = field(&model, &["flake", key]);
        assert_eq!(row.descriptor.value_kind.as_deref(), Some("string"));
    }

    let path = field(&model, &["path"]);
    assert_eq!(path.descriptor.value_kind.as_deref(), Some("nixPath"));
    assert_eq!(path.descriptor.source_form.as_deref(), Some("nix_path"));
    assert_eq!(
        path.descriptor.selection_policy.as_deref(),
        Some("file_picker")
    );
}

#[test]
fn leading_comment_block_rules() {
    let source = "# one\n  # two\n  x = 1; # trailing\n\n# far\n\ny = 2;\n";
    let x_start = source.find("x = 1").unwrap();
    let (span, lines) = leading_comment_block(source, x_start).unwrap();
    assert_eq!(lines, vec!["# one", "# two"]);
    assert_eq!(span.start, 0);
    assert_eq!(span.end, line_start(source, x_start));

    // Blank line breaks ownership.
    let y_start = source.find("y = 2").unwrap();
    assert!(leading_comment_block(source, y_start).is_none());

    // Inline trailing comment does not start a leading block for the next line.
    let source = "a = 1; # inline\nb = 2;\n";
    assert!(leading_comment_block(source, source.find("b").unwrap()).is_none());

    // Block comment only lines are supported.
    let source = "/* block\n   comment */\nx = 1;\n";
    let (_, lines) = leading_comment_block(source, source.find("x = 1").unwrap()).unwrap();
    assert_eq!(lines, vec!["/* block", "comment */"]);
}

#[test]
fn import_projection_links_and_deduplication() {
    let source = r#"{
  a = import ./foo/bar.nix;
  b = import "../pkg.nix" { };
  c = import ./foo/bar.nix;
}
"#;
    let model = parse_document("dir/file.nix", source);
    assert_eq!(model.links.len(), 3);
    let unique: std::collections::HashSet<_> = model.links.iter().map(|link| &link.id).collect();
    assert_eq!(unique.len(), model.links.len());

    let first_import_start = source.find("import ./foo/bar.nix").unwrap();
    let first = model
        .links
        .iter()
        .find(|link| link.id == format!("import:dir/file.nix:{first_import_start}"))
        .unwrap();
    assert_eq!(first.kind, "projects-to");
    assert_eq!(first.view, "file_overview");
    assert_eq!(first.target, "dir/foo/bar.nix");
    let import_node = model.node(&first.source).unwrap();
    assert_eq!(import_node.kind, "import");
    assert_eq!(import_node.class, CLASS_EXPRESSION);
    assert_eq!(import_node.span.start, first_import_start);
    assert_eq!(first.source_anchors, vec![import_node.span]);
    assert_eq!(first.meta.source, nve_model::ProvenanceSource::Syntax);
    assert_eq!(first.meta.state, nve_model::FactState::Ready);

    let second = model
        .links
        .iter()
        .find(|link| link.target == "pkg.nix")
        .unwrap();
    assert!(second.id.starts_with("import:dir/file.nix:"));

    // Third import is a separate expression with a distinct link id.
    let third_start = source.rfind("import ./foo/bar.nix").unwrap();
    assert!(model
        .links
        .iter()
        .any(|link| link.id == format!("import:dir/file.nix:{third_start}")));

    // Import argument container uses arg1 in a multi-argument application chain.
    let row_b = field(&model, &["b"]);
    let call_b = row_b
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "import")
        .unwrap();
    assert_eq!(call_b.callee.as_deref(), Some("import"));
    let arg1 = container(&model, &["b", "arg1"], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(arg1.parent.as_deref(), Some(call_b.id.as_str()));

    // Source spans are exact.
    let span = Span::new(0, source.len());
    assert!(span.contains(import_node.span.start));
}
