use nve_model::{
    CLASS_CONTAINER, CLASS_EXPRESSION, CLASS_FIELD_ROW, KIND_LITERAL_ATTRSET,
    KIND_VIRTUAL_CONTAINER,
};
use nve_syntax::{content_hash, model_file};
use std::path::Path;

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn has_field(model: &nve_model::DocumentModel, path: &[&str]) -> bool {
    !model.fields_by_path(path).is_empty()
}

fn has_container(model: &nve_model::DocumentModel, path: &[&str], kind: Option<&str>) -> bool {
    !model.containers_by_path(path, kind).is_empty()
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
fn own_flake_nix_models_losslessly() {
    let model = model_file(repo_root(), "flake.nix").unwrap();
    assert_eq!(model.file, "flake.nix");
    assert_eq!(model.hash, content_hash(&model.source));

    let root = model.root_node().unwrap();
    assert_eq!(root.id, "root");
    assert_eq!(root.class, CLASS_CONTAINER);
    assert_eq!(root.kind, KIND_LITERAL_ATTRSET);
    assert!(root.attr_path.is_empty());
    assert!(root.is_leaf == Some(false));

    // Root literal attrset with inputs.nixpkgs.url creates a virtual input tag.
    assert!(root.tags.contains(&"flake_input:nixpkgs".to_string()));
    assert!(!root.tags.iter().any(|tag| tag.starts_with("flake_output:")));

    assert!(has_field(&model, &["description"]));
    assert!(has_container(&model, &["inputs"], None));
    assert!(has_container(
        &model,
        &["inputs", "nixpkgs"],
        Some(KIND_VIRTUAL_CONTAINER)
    ));
    assert!(has_field(&model, &["inputs", "nixpkgs", "url"]));

    assert!(has_field(&model, &["outputs"]));
    let outputs = model.fields_by_path(&["outputs"]).remove(0);
    let function = outputs
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "function")
        .unwrap();
    assert_eq!(function.params, vec!["self", "nixpkgs"]);
    assert!(has_container(
        &model,
        &["outputs"],
        Some(KIND_LITERAL_ATTRSET)
    ));

    assert!(has_container(
        &model,
        &["outputs", "packages"],
        Some(KIND_VIRTUAL_CONTAINER)
    ));
    assert!(has_container(
        &model,
        &["outputs", "packages", "x86_64-linux"],
        Some(KIND_LITERAL_ATTRSET)
    ));
    assert!(has_field(
        &model,
        &["outputs", "packages", "x86_64-linux", "default"]
    ));
    assert!(has_field(
        &model,
        &["outputs", "packages", "x86_64-linux", "nix-visual-editor"]
    ));
    assert!(has_field(
        &model,
        &["outputs", "apps", "x86_64-linux", "default", "type"]
    ));
    assert!(has_field(
        &model,
        &["outputs", "apps", "x86_64-linux", "default", "program"]
    ));
    assert!(has_field(&model, &["outputs", "nixosModules", "default"]));

    let app_type = model
        .fields_by_path(&["outputs", "apps", "x86_64-linux", "default", "type"])
        .remove(0);
    assert_eq!(app_type.descriptor.value_kind.as_deref(), Some("enum"));
    assert_eq!(app_type.descriptor.choices[0].value, "app");

    // Literal imports produce projection links with normalized targets.
    let targets: Vec<&str> = model
        .links
        .iter()
        .map(|link| link.target.as_str())
        .collect();
    assert!(targets.contains(&"nix/module.nix"));
    for link in &model.links {
        assert!(link.id.starts_with("import:flake.nix:"));
        assert_eq!(link.kind, "projects-to");
        assert_eq!(link.view, "file_overview");
        assert!(model.node(&link.source).is_some());
    }
    let unique: std::collections::HashSet<_> = model.links.iter().map(|link| &link.id).collect();
    assert_eq!(unique.len(), model.links.len());
}

#[test]
fn own_module_nix_models_module_form_and_calls() {
    let model = model_file(repo_root(), "nix/module.nix").unwrap();
    let root = model.root_node().unwrap();
    assert_eq!(root.class, CLASS_EXPRESSION);
    assert_eq!(root.kind, "function");
    assert!(root.tags.iter().any(|tag| tag == "module_form"));
    assert_eq!(root.params, vec!["config", "lib", "pkgs", "..."]);
    assert_eq!(root.scope_id.as_deref(), Some("s0"));

    let root_scope = model
        .scopes
        .iter()
        .find(|scope| scope.owner.as_deref() == Some("root"))
        .unwrap();
    assert_eq!(root_scope.parent.as_deref(), Some("s0"));
    assert!(root_scope.open);
    for name in ["config", "lib", "pkgs"] {
        let binding = root_scope
            .bindings
            .iter()
            .find(|binding| binding.name == name)
            .unwrap();
        assert_eq!(binding.kind, "module_arg");
    }

    // Module body literal attrset is in the lambda parameter scope.
    let body = container(&model, &[], Some(KIND_LITERAL_ATTRSET));
    assert_eq!(body.parent.as_deref(), Some("root"));
    assert_eq!(body.scope_id.as_deref(), Some(root_scope.id.as_str()));

    assert!(has_field(
        &model,
        &["options", "programs", "nix-visual-editor", "enable"]
    ));
    assert!(has_container(
        &model,
        &["options", "programs", "nix-visual-editor"],
        Some(KIND_LITERAL_ATTRSET)
    ));
    assert!(has_field(
        &model,
        &["options", "programs", "nix-visual-editor", "package"]
    ));
    assert!(has_container(
        &model,
        &[
            "options",
            "programs",
            "nix-visual-editor",
            "package",
            "arg0"
        ],
        Some(KIND_LITERAL_ATTRSET)
    ));
    assert!(has_field(
        &model,
        &[
            "options",
            "programs",
            "nix-visual-editor",
            "package",
            "arg0",
            "description"
        ]
    ));
    assert!(has_container(
        &model,
        &["config", "arg1"],
        Some(KIND_LITERAL_ATTRSET)
    ));
    assert!(has_field(
        &model,
        &["config", "arg1", "environment", "systemPackages"]
    ));

    let package = model
        .fields_by_path(&["options", "programs", "nix-visual-editor", "package"])
        .remove(0);
    let mk_option = package
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "call")
        .unwrap();
    assert_eq!(mk_option.callee.as_deref(), Some("lib.mkOption"));

    let config = model.fields_by_path(&["config"]).remove(0);
    let mk_if = config
        .children
        .iter()
        .map(|id| model.node(id).unwrap())
        .find(|node| node.kind == "call")
        .unwrap();
    assert_eq!(mk_if.callee.as_deref(), Some("lib.mkIf"));
}

#[test]
fn own_package_and_dev_shell_nix_parse() {
    for (file, expected_callee, expected_params) in [
        (
            "package.nix",
            "rustPlatform.buildRustPackage",
            vec![
                "lib",
                "rustPlatform",
                "pkg-config",
                "wrapGAppsHook4",
                "gtk4",
                "libadwaita",
                "glib",
                "xvfb-run",
            ],
        ),
        ("nix/dev-shell.nix", "pkgs.mkShell", vec!["pkgs"]),
    ] {
        let model = model_file(repo_root(), file).unwrap();
        assert_eq!(model.hash, content_hash(&model.source));
        let root = model.root_node().unwrap();
        assert_eq!(root.class, CLASS_EXPRESSION);
        assert_eq!(root.kind, "function");
        assert_eq!(root.params, expected_params);
        assert!(!root.tags.iter().any(|tag| tag == "module_form"));

        let call = model
            .nodes
            .iter()
            .find(|node| node.kind == "call" && node.callee.as_deref() == Some(expected_callee))
            .unwrap_or_else(|| panic!("missing call {expected_callee} in {file}"));
        assert_eq!(call.class, CLASS_EXPRESSION);
        assert!(has_container(&model, &["arg0"], Some(KIND_LITERAL_ATTRSET)));
        let arg0 = model
            .containers_by_path(&["arg0"], Some(KIND_LITERAL_ATTRSET))
            .remove(0);
        assert!(call.children.contains(&arg0.id));
        assert_eq!(arg0.parent.as_deref(), Some(call.id.as_str()));
        assert_eq!(
            arg0.is_leaf,
            Some(!expected_callee.contains("buildRustPackage"))
        );

        // Every field row is source-backed and has exact value text.
        for row in model
            .nodes
            .iter()
            .filter(|node| node.class == CLASS_FIELD_ROW)
        {
            if !row.is_dynamic {
                assert!(row.editable);
            }
            if let Some(value_span) = row.value_span {
                if let Some(value_text) = &row.value_text {
                    assert_eq!(&model.source[value_span.start..value_span.end], value_text);
                }
            }
        }
    }
}

#[test]
fn model_file_reports_missing_file() {
    let error = model_file(repo_root(), "does-not-exist.nix").unwrap_err();
    assert!(error.contains("does-not-exist.nix"));
}
