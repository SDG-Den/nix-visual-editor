use nve_core::parse_document;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn print_tree(model: &nve_model::DocumentModel, id: &str, depth: usize, map: &HashMap<String, &nve_model::ModelNode>) {
    let Some(node) = map.get(id) else { return };
    let indent = "  ".repeat(depth);
    println!(
        "{}{} [{} {}] name={:?} leaf={:?} span={}..{}",
        indent,
        node.id,
        node.class,
        node.kind,
        node.name,
        node.is_leaf,
        node.span.start,
        node.span.end
    );
    for child in &node.children {
        print_tree(model, child, depth + 1, map);
    }
}

#[test]
fn inspect_own_flake_and_module() {
    let root = workspace_root();
    for file in ["flake.nix", "nix/module.nix", "package.nix"] {
        let source = fs::read_to_string(root.join(file)).unwrap();
        let model = parse_document(file, &source);
        let map: HashMap<String, &nve_model::ModelNode> = model.nodes.iter().map(|n| (n.id.clone(), n)).collect();
        println!("\n=== {file} root={} errors={} ===", model.root, model.diagnostics.len());
        print_tree(&model, &model.root, 0, &map);
    }
}
