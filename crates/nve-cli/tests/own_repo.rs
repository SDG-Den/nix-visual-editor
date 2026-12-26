use nve_model::{DocumentModel, ModelNode};
use nve_tooling::{file_overview, lock_graph, SchemaRuntime};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn load_model(root: &Path, file: &str) -> DocumentModel {
    let mut model = nve_syntax::model_file(root, file).unwrap();
    SchemaRuntime::load_builtin().enrich(&mut model);
    model
}

fn field<'a>(model: &'a DocumentModel, path: &[&str]) -> &'a ModelNode {
    let found = model.fields_by_path(path);
    assert_eq!(found.len(), 1, "field {path:?}");
    found[0]
}

fn container<'a>(model: &'a DocumentModel, path: &[&str], kind: &str) -> &'a ModelNode {
    let found = model.containers_by_path(path, Some(kind));
    assert_eq!(found.len(), 1, "container {path:?} {kind}");
    found[0]
}

fn child_by_kind<'a>(model: &'a DocumentModel, node: &'a ModelNode, kind: &str) -> &'a ModelNode {
    let found: Vec<&ModelNode> = node
        .children
        .iter()
        .filter_map(|id| model.node(id))
        .filter(|child| child.kind == kind)
        .collect();
    assert_eq!(found.len(), 1, "child {kind} of {}", node.id);
    found[0]
}

#[test]
fn own_flake_model_matches_contract() {
    let root = repo_root();
    let model = load_model(&root, "flake.nix");
    assert!(model.diagnostics.is_empty(), "{:?}", model.diagnostics);
    assert_eq!(model.schema_version.as_deref(), Some("part1-2026-12-26"));
    let root_node = model.root_node().unwrap();
    assert_eq!(root_node.id, "root");
    assert_eq!(root_node.class, "container");
    assert_eq!(root_node.kind, "literal_attrset");
    assert_eq!(root_node.is_leaf, Some(false));
    assert!(root_node.tags.contains(&"flake_input:nixpkgs".to_string()));

    let description = field(&model, &["description"]);
    assert_eq!(description.descriptor.value_kind.as_deref(), Some("string"));
    assert_eq!(
        description.descriptor.schema_source.as_deref(),
        Some("part1")
    );

    let inputs = container(&model, &["inputs"], "literal_attrset");
    assert_eq!(inputs.is_leaf, Some(false));
    let nixpkgs = container(&model, &["inputs", "nixpkgs"], "virtual_container");
    assert_eq!(nixpkgs.is_leaf, Some(true));
    let url = field(&model, &["inputs", "nixpkgs", "url"]);
    assert_eq!(url.descriptor.value_kind.as_deref(), Some("flakeRef"));
    assert!(url.descriptor.raw_fallback);

    let outputs = field(&model, &["outputs"]);
    let function = child_by_kind(&model, outputs, "function");
    assert_eq!(
        function.params,
        vec!["self".to_string(), "nixpkgs".to_string()]
    );
    let body = container(&model, &["outputs"], "literal_attrset");
    assert_eq!(function.children.iter().any(|id| id == &body.id), true);

    let packages = container(&model, &["outputs", "packages"], "virtual_container");
    assert_eq!(packages.is_leaf, Some(false));
    let packages_linux = container(
        &model,
        &["outputs", "packages", "x86_64-linux"],
        "literal_attrset",
    );
    assert_eq!(packages_linux.is_leaf, Some(true));
    field(&model, &["outputs", "packages", "x86_64-linux", "default"]);
    field(
        &model,
        &["outputs", "packages", "x86_64-linux", "nix-visual-editor"],
    );

    let apps_linux = container(
        &model,
        &["outputs", "apps", "x86_64-linux"],
        "virtual_container",
    );
    assert_eq!(apps_linux.is_leaf, Some(false));
    let app_default = container(
        &model,
        &["outputs", "apps", "x86_64-linux", "default"],
        "literal_attrset",
    );
    assert_eq!(app_default.is_leaf, Some(true));
    field(
        &model,
        &["outputs", "apps", "x86_64-linux", "default", "type"],
    );
    field(
        &model,
        &["outputs", "apps", "x86_64-linux", "default", "program"],
    );
    let app_type = field(
        &model,
        &["outputs", "apps", "x86_64-linux", "default", "type"],
    );
    assert_eq!(
        app_type.descriptor.selection_policy.as_deref(),
        Some("closed_enum")
    );
    assert!(app_type
        .descriptor
        .choices
        .iter()
        .any(|choice| choice.value == "app"));

    let dev_linux = container(
        &model,
        &["outputs", "devShells", "x86_64-linux"],
        "virtual_container",
    );
    assert_eq!(dev_linux.is_leaf, Some(true));
    field(&model, &["outputs", "devShells", "x86_64-linux", "default"]);

    let checks_linux = container(
        &model,
        &["outputs", "checks", "x86_64-linux"],
        "virtual_container",
    );
    assert_eq!(checks_linux.is_leaf, Some(true));
    for name in [
        "default",
        "package",
        "catalog",
        "model",
        "moduleEval",
        "uiSmoke",
        "vmInstall",
    ] {
        field(&model, &["outputs", "checks", "x86_64-linux", name]);
    }

    let modules = container(&model, &["outputs", "nixosModules"], "virtual_container");
    assert_eq!(modules.is_leaf, Some(true));
    let module_default = field(&model, &["outputs", "nixosModules", "default"]);
    child_by_kind(&model, module_default, "import");

    assert!(!model
        .nodes
        .iter()
        .any(|node| node.attr_path.iter().any(|part| part == "legacyPackages")));
    let links: Vec<_> = model
        .links
        .iter()
        .filter(|link| link.kind == "projects-to" && link.view == "file_overview")
        .collect();
    assert!(!links.is_empty());
    assert!(links.iter().any(|link| link.target == "nix/module.nix"));
    let unique: std::collections::HashSet<_> = links.iter().map(|link| &link.id).collect();
    assert_eq!(unique.len(), links.len());
}

#[test]
fn own_module_package_and_dev_shell_models() {
    let root = repo_root();
    let module = load_model(&root, "nix/module.nix");
    assert!(module.diagnostics.is_empty(), "{:?}", module.diagnostics);
    let root_node = module.root_node().unwrap();
    assert_eq!(root_node.class, "expression");
    assert_eq!(root_node.kind, "function");
    for name in ["config", "lib", "pkgs", "..."] {
        assert!(root_node.params.iter().any(|param| param == name), "{name}");
    }
    let options = container(&module, &["options"], "literal_attrset");
    assert_eq!(options.is_leaf, Some(false));
    let programs = container(&module, &["options", "programs"], "virtual_container");
    assert_eq!(programs.is_leaf, Some(false));
    let nve_options = container(
        &module,
        &["options", "programs", "nix-visual-editor"],
        "literal_attrset",
    );
    assert_eq!(nve_options.is_leaf, Some(true));
    field(
        &module,
        &["options", "programs", "nix-visual-editor", "enable"],
    );
    let package = field(
        &module,
        &["options", "programs", "nix-visual-editor", "package"],
    );
    let mk_option = child_by_kind(&module, package, "call");
    assert_eq!(mk_option.callee.as_deref(), Some("lib.mkOption"));
    let arg0 = container(
        &module,
        &[
            "options",
            "programs",
            "nix-visual-editor",
            "package",
            "arg0",
        ],
        "literal_attrset",
    );
    assert_eq!(arg0.is_leaf, Some(true));
    for name in ["type", "default", "description"] {
        field(
            &module,
            &[
                "options",
                "programs",
                "nix-visual-editor",
                "package",
                "arg0",
                name,
            ],
        );
    }
    let type_field = field(
        &module,
        &[
            "options",
            "programs",
            "nix-visual-editor",
            "package",
            "arg0",
            "type",
        ],
    );
    assert_eq!(
        type_field.descriptor.schema_source.as_deref(),
        Some("part1")
    );

    let config = field(&module, &["config"]);
    let mk_if = child_by_kind(&module, config, "call");
    assert_eq!(mk_if.callee.as_deref(), Some("lib.mkIf"));
    let arg1 = container(&module, &["config", "arg1"], "literal_attrset");
    assert_eq!(arg1.is_leaf, Some(false));
    let system_packages = field(
        &module,
        &["config", "arg1", "environment", "systemPackages"],
    );
    child_by_kind(&module, system_packages, "list");

    let package = load_model(&root, "package.nix");
    assert!(package.diagnostics.is_empty(), "{:?}", package.diagnostics);
    let package_root = package.root_node().unwrap();
    assert_eq!(package_root.kind, "function");
    let meta = container(&package, &["arg0", "meta"], "literal_attrset");
    assert_eq!(meta.is_leaf, Some(true));
    for path in [
        vec!["arg0", "meta", "description"],
        vec!["arg0", "meta", "license"],
        vec!["arg0", "meta", "mainProgram"],
        vec!["arg0", "nativeBuildInputs"],
        vec!["arg0", "buildInputs"],
        vec!["arg0", "checkPhase"],
    ] {
        field(&package, &path);
    }

    let dev_shell = load_model(&root, "nix/dev-shell.nix");
    assert!(
        dev_shell.diagnostics.is_empty(),
        "{:?}",
        dev_shell.diagnostics
    );
    assert_eq!(dev_shell.root_node().unwrap().kind, "function");
    for path in [
        vec!["arg0", "nativeBuildInputs"],
        vec!["arg0", "buildInputs"],
        vec!["arg0", "packages"],
        vec!["arg0", "RUST_SRC_PATH"],
    ] {
        field(&dev_shell, &path);
    }
}

#[test]
fn own_overview_and_lock_match_contract() {
    let root = repo_root();
    let overview = file_overview(&root).unwrap();
    assert_eq!(overview.root, "flake.nix");
    assert!(overview
        .nodes
        .iter()
        .any(|node| node.id == "flake.nix" && node.kind == "flake"));
    assert!(overview
        .nodes
        .iter()
        .any(|node| node.id == "flake.lock" && node.kind == "lock_file"));
    assert!(overview
        .nodes
        .iter()
        .any(|node| node.id == "nix/module.nix" && node.kind == "file"));
    assert!(overview
        .nodes
        .iter()
        .any(|node| node.id == "package.nix" && node.kind == "file"));
    assert!(overview
        .nodes
        .iter()
        .any(|node| node.id == "nix/dev-shell.nix" && node.kind == "file"));
    assert!(overview.edges.iter().any(|edge| {
        edge.source == "flake.nix"
            && edge.target == "nix/module.nix"
            && edge.kind == "import"
            && !edge.unresolved
    }));
    for target in ["package.nix", "nix/dev-shell.nix"] {
        assert!(overview.edges.iter().any(|edge| {
            edge.source == "flake.nix" && edge.target == target && !edge.unresolved
        }));
    }
    assert!(overview.edges.iter().any(|edge| {
        edge.source == "flake.lock"
            && edge.target == "lock:nixpkgs"
            && edge.kind == "lock_resolution"
    }));
    assert!(overview.edges.iter().any(|edge| {
        edge.source == "flake.nix" && edge.target == "lock:nixpkgs" && edge.kind == "flake_input"
    }));
    assert!(!overview
        .nodes
        .iter()
        .any(|node| node.kind == "flake_output"));
    let ids: std::collections::HashSet<_> = overview.edges.iter().map(|edge| &edge.id).collect();
    assert_eq!(ids.len(), overview.edges.len());

    let lock = lock_graph(&root).unwrap();
    assert!(lock.diagnostics.is_empty(), "{:?}", lock.diagnostics);
    assert_eq!(lock.version, Some(7));
    assert_eq!(lock.root.as_deref(), Some("root"));
    assert_eq!(lock.freshness.state, "current");
    let nixpkgs = lock
        .nodes
        .iter()
        .find(|node| node.id == "lock:nixpkgs")
        .unwrap();
    assert_eq!(nixpkgs.kind, "lock_node");
    assert_eq!(nixpkgs.freshness.as_deref(), Some("current"));
    assert_eq!(nixpkgs.original.as_ref().unwrap()["owner"], "NixOS");
    assert_eq!(nixpkgs.locked.as_ref().unwrap()["owner"], "NixOS");
    assert!(lock.edges.iter().any(|edge| {
        edge.source == "lock:root" && edge.target == "lock:nixpkgs" && edge.kind == "lock_input"
    }));
}

#[test]
fn cli_commands_emit_json_for_own_repo() {
    let root = repo_root();
    let binary = env!("CARGO_BIN_EXE_nve-cli");
    for (args, check) in [
        (vec!["model", "flake.nix"], "flake"),
        (vec!["overview"], "overview"),
        (vec!["lock"], "lock"),
    ] {
        let output = Command::new(binary)
            .args(&args)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        match check {
            "flake" => assert_eq!(value["file"], "flake.nix"),
            "overview" => assert_eq!(value["root"], "flake.nix"),
            "lock" => assert_eq!(value["version"], 7),
            _ => unreachable!(),
        }
    }
}
