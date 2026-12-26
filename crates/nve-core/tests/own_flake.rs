use nve_core::{content_hash, file_overview, list_files, lock_graph, model_file, parse_document, Workspace};
use nve_model::{DocumentModel, ModelNode};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn by_id(model: &DocumentModel) -> HashMap<String, &ModelNode> {
    model.nodes.iter().map(|n| (n.id.clone(), n)).collect()
}

fn find_field<'a>(model: &'a DocumentModel, path: &[&str]) -> Option<&'a ModelNode> {
    model.nodes.iter().find(|node| {
        node.class == "field_row"
            && node.attr_path.len() == path.len()
            && node.attr_path.iter().zip(path.iter()).all(|(a, b)| a == b)
    })
}

fn find_container<'a>(model: &'a DocumentModel, path: &[&str], kind: Option<&str>) -> Option<&'a ModelNode> {
    model.nodes.iter().find(|node| {
        node.class == "container"
            && node.attr_path.len() == path.len()
            && node.attr_path.iter().zip(path.iter()).all(|(a, b)| a == b)
            && kind.map(|k| node.kind == k).unwrap_or(true)
    })
}

#[test]
fn own_flake_model() {
    let root = workspace_root();
    let model = model_file(&root, "flake.nix").expect("model flake.nix");
    assert!(model.diagnostics.is_empty(), "unexpected parse diagnostics: {:?}", model.diagnostics);
    let map = by_id(&model);
    let root_node = map.get(&model.root).expect("root node");
    assert_eq!(root_node.class, "container");
    assert_eq!(root_node.kind, "literal_attrset");
    assert_eq!(root_node.is_leaf, Some(false));
    assert_eq!(root_node.attr_path.len(), 0);

    assert!(find_field(&model, &["description"]).is_some());
    assert!(find_field(&model, &["outputs"]).is_some());
    let url = find_field(&model, &["inputs", "nixpkgs", "url"]).expect("inputs.nixpkgs.url");
    assert_eq!(url.value_kind.as_deref(), Some("string"));
    let nixpkgs = find_container(&model, &["inputs", "nixpkgs"], Some("virtual_container"))
        .expect("nixpkgs virtual container");
    assert_eq!(nixpkgs.is_leaf, Some(true));

    let outputs_field = find_field(&model, &["outputs"]).unwrap();
    let lambda = map.get(&outputs_field.children[0]).expect("outputs expression");
    assert_eq!(lambda.class, "expression");
    assert_eq!(lambda.kind, "function");
    let params = lambda.params.clone().unwrap_or_default();
    assert_eq!(params, vec!["self".to_string(), "nixpkgs".to_string()]);

    let packages_linux = find_container(
        &model,
        &["outputs", "packages", "x86_64-linux"],
        Some("virtual_container"),
    )
    .expect("packages.x86_64-linux");
    assert_eq!(packages_linux.is_leaf, Some(true));
    assert!(find_field(&model, &["outputs", "packages", "x86_64-linux", "default"]).is_some());
    assert!(find_field(
        &model,
        &["outputs", "packages", "x86_64-linux", "nix-visual-editor"]
    )
    .is_some());

    let apps_default = find_container(
        &model,
        &["outputs", "apps", "x86_64-linux", "default"],
        Some("literal_attrset"),
    )
    .expect("apps default container");
    assert_eq!(apps_default.is_leaf, Some(true));
    assert!(find_field(
        &model,
        &["outputs", "apps", "x86_64-linux", "default", "type"]
    )
    .is_some());
    assert!(find_field(
        &model,
        &["outputs", "apps", "x86_64-linux", "default", "program"]
    )
    .is_some());

    let dev = find_container(
        &model,
        &["outputs", "devShells", "x86_64-linux"],
        Some("virtual_container"),
    )
    .expect("devShells.x86_64-linux");
    assert_eq!(dev.is_leaf, Some(true));
    assert!(find_field(&model, &["outputs", "devShells", "x86_64-linux", "default"]).is_some());

    let checks = find_container(
        &model,
        &["outputs", "checks", "x86_64-linux"],
        Some("virtual_container"),
    )
    .expect("checks.x86_64-linux");
    assert_eq!(checks.is_leaf, Some(true));

    let modules = find_container(
        &model,
        &["outputs", "nixosModules"],
        Some("virtual_container"),
    )
    .expect("nixosModules");
    assert_eq!(modules.is_leaf, Some(true));
    let module_field = find_field(&model, &["outputs", "nixosModules", "default"]).unwrap();
    let import_node = map.get(&module_field.children[0]).expect("import expression");
    assert_eq!(import_node.kind, "import");

    assert!(model
        .nodes
        .iter()
        .all(|node| !node.attr_path.iter().any(|seg| seg == "legacyPackages")));
    assert_eq!(model.hash, content_hash(&model.source));
}

#[test]
fn module_and_package_models() {
    let root = workspace_root();
    let module_source = fs::read_to_string(root.join("nix/module.nix")).unwrap();
    let module = parse_document("nix/module.nix", &module_source);
    assert!(module.diagnostics.is_empty());
    let map = by_id(&module);
    let root_node = map.get(&module.root).unwrap();
    assert_eq!(root_node.kind, "function");
    let params = root_node.params.clone().unwrap_or_default();
    assert!(params.contains(&"config".to_string()));
    assert!(params.contains(&"lib".to_string()));
    assert!(params.contains(&"pkgs".to_string()));

    let options_container = find_container(
        &module,
        &["options", "programs", "nix-visual-editor"],
        Some("literal_attrset"),
    )
    .expect("module options container");
    assert_eq!(options_container.is_leaf, Some(true));
    let package_field = find_field(
        &module,
        &["options", "programs", "nix-visual-editor", "package"],
    )
    .expect("package option field");
    let package_call = map.get(&package_field.children[0]).unwrap();
    assert_eq!(package_call.kind, "call");
    let mk_option_arg = package_call
        .children
        .iter()
        .filter_map(|id| map.get(id))
        .find(|node| node.class == "container" && node.name.as_deref() == Some("arg0"))
        .expect("mkOption argument container");
    assert_eq!(mk_option_arg.is_leaf, Some(true));
    assert!(find_field(
        &module,
        &[
            "options",
            "programs",
            "nix-visual-editor",
            "package",
            "arg0",
            "type"
        ]
    )
    .is_some());

    let config_field = find_field(&module, &["config"]).expect("config field");
    let config_call = map.get(&config_field.children[0]).unwrap();
    assert_eq!(config_call.kind, "call");
    let mkif_arg = config_call
        .children
        .iter()
        .filter_map(|id| map.get(id))
        .find(|node| node.class == "container" && node.name.as_deref() == Some("arg1"))
        .expect("mkIf config container");
    assert_eq!(mkif_arg.is_leaf, Some(false));
    assert!(find_field(
        &module,
        &["config", "arg1", "environment", "systemPackages"]
    )
    .is_some());

    let package_source = fs::read_to_string(root.join("package.nix")).unwrap();
    let package = parse_document("package.nix", &package_source);
    assert!(package.diagnostics.is_empty());
    let package_root = package.nodes.iter().find(|n| n.id == package.root).unwrap();
    assert_eq!(package_root.kind, "function");
    assert!(package
        .nodes
        .iter()
        .any(|node| node.class == "container" && node.name.as_deref() == Some("meta") && node.is_leaf == Some(true)));
}

#[test]
fn file_overview_and_lock_graph() {
    let root = workspace_root();
    let files = list_files(&root).expect("list files");
    assert!(files.iter().any(|f| f == "flake.nix"));
    assert!(files.iter().any(|f| f == "nix/module.nix"));
    assert!(files.iter().any(|f| f == "package.nix"));
    assert!(files.iter().any(|f| f == "flake.lock"));

    let overview = file_overview(&root).expect("overview");
    assert_eq!(overview.root, "flake.nix");
    assert!(overview.nodes.iter().any(|n| n.id == "flake.nix" && n.kind == "flake"));
    assert!(overview.nodes.iter().any(|n| n.id == "flake.lock" && n.kind == "lock_file"));
    assert!(overview
        .edges
        .iter()
        .any(|e| e.source == "flake.nix" && e.target == "nix/module.nix" && e.kind == "import"));
    assert!(overview
        .edges
        .iter()
        .any(|e| e.source == "flake.nix" && e.target == "package.nix" && !e.unresolved));
    assert!(overview
        .edges
        .iter()
        .any(|e| e.source == "flake.nix" && e.target == "nix/dev-shell.nix"));

    let lock = lock_graph(&root).expect("lock graph");
    assert_eq!(lock.version, Some(7));
    assert!(lock.root.is_some());
    assert!(lock.nodes.iter().any(|n| n.kind == "lock_node"));
    assert!(lock.edges.iter().any(|e| e.kind == "lock_input"));
    assert!(lock.diagnostics.is_empty());
}

#[test]
fn add_and_delete_field_round_trip() {
    let root = workspace_root();
    let flake_source = fs::read_to_string(root.join("flake.nix")).unwrap();
    let temp = std::env::temp_dir().join(format!(
        "nve-add-field-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    fs::write(temp.join("flake.nix"), &flake_source).unwrap();
    let mut workspace = Workspace::new(&temp);
    let model = workspace.model("flake.nix").unwrap();
    let added = workspace
        .add_field("flake.nix", &model.hash, &model.root, "testField", "\"value\"")
        .expect("add field");
    assert!(find_field(&added, &["testField"]).is_some());
    let added_source = fs::read_to_string(temp.join("flake.nix")).unwrap();
    assert!(added_source.contains("testField = \"value\";"));
    let added_field = find_field(&added, &["testField"]).unwrap().clone();
    let removed = workspace
        .delete_field("flake.nix", &added.hash, &added_field.id)
        .expect("delete field");
    assert!(find_field(&removed, &["testField"]).is_none());
    assert_eq!(fs::read_to_string(temp.join("flake.nix")).unwrap(), flake_source);
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn anchored_edit_undo_redo_and_view_purity() {
    let root = workspace_root();
    let flake_source = fs::read_to_string(root.join("flake.nix")).unwrap();
    let temp = std::env::temp_dir().join(format!(
        "nve-own-flake-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    let flake_path = temp.join("flake.nix");
    fs::write(&flake_path, &flake_source).unwrap();

    let before_hash = content_hash(&fs::read_to_string(&flake_path).unwrap());
    let _ = model_file(&temp, "flake.nix").unwrap();
    let _ = file_overview(&temp).unwrap();
    let _ = lock_graph(&temp).unwrap();
    assert_eq!(before_hash, content_hash(&fs::read_to_string(&flake_path).unwrap()));

    let mut workspace = Workspace::new(&temp);
    let model = workspace.model("flake.nix").unwrap();
    let description = find_field(&model, &["description"]).expect("description field");
    let edited = workspace
        .edit_field(
            "flake.nix",
            &model.hash,
            &description.id,
            "\"Nix Visual Editor Updated\"",
        )
        .expect("edit description");
    assert!(!edited.diagnostics.is_empty() || edited.nodes.iter().any(|n| n.value_text.as_deref().map(|v| v.contains("Updated")).unwrap_or(false)));
    let after_edit = fs::read_to_string(&flake_path).unwrap();
    assert!(after_edit.contains("Nix Visual Editor Updated"));
    assert!(after_edit.contains("inputs.nixpkgs.url = \"github:NixOS/nixpkgs/nixos-unstable\";"));
    assert_eq!(
        after_edit.replace("\"Nix Visual Editor Updated\"", "\"Nix Visual Editor\""),
        flake_source
    );

    let undone = workspace.undo("flake.nix").expect("undo");
    assert_eq!(fs::read_to_string(&flake_path).unwrap(), flake_source);
    assert_eq!(undone.hash, before_hash);

    let redone = workspace.redo("flake.nix").expect("redo");
    assert!(fs::read_to_string(&flake_path).unwrap().contains("Updated"));
    assert!(redone.hash != before_hash);

    let raw = workspace
        .edit_raw("flake.nix", &redone.hash, &flake_source)
        .expect("raw edit");
    assert_eq!(raw.hash, before_hash);

    let _ = fs::remove_dir_all(&temp);
}
