use serde_json::Value;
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

fn temp_dir(name: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("nve-cli-{name}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_cli(dir: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_nve-cli"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "nve-cli {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn field_id(model: &Value, path: &[&str]) -> String {
    model["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| {
            node["class"] == "field_row"
                && node["attr_path"]
                    .as_array()
                    .map(|parts| {
                        parts.len() == path.len()
                            && parts
                                .iter()
                                .zip(path.iter())
                                .all(|(part, wanted)| part.as_str() == Some(*wanted))
                    })
                    .unwrap_or(false)
        })
        .unwrap_or_else(|| panic!("field {path:?} missing"))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn cli_edit_field_add_delete_round_trip() {
    let root = repo_root();
    let dir = temp_dir("edit");
    let original = std::fs::read_to_string(root.join("flake.nix")).unwrap();
    std::fs::write(dir.join("flake.nix"), &original).unwrap();

    let model = run_cli(&dir, &["model", "flake.nix"]);
    let description = field_id(&model, &["description"]);
    let updated = run_cli(
        &dir,
        &[
            "edit-field",
            ".",
            "flake.nix",
            &description,
            "\"Nix Visual Editor Updated\"",
        ],
    );
    assert_eq!(
        field_id(&updated, &["description"]),
        description,
        "field id stays stable for unchanged structure"
    );
    let edited = std::fs::read_to_string(dir.join("flake.nix")).unwrap();
    assert!(edited.contains("description = \"Nix Visual Editor Updated\";"));
    assert_eq!(
        edited.replace(
            "\"Nix Visual Editor Updated\"",
            "\"Nix Visual Editor: a visual code editor for Nix\""
        ),
        original
    );

    let with_field = run_cli(
        &dir,
        &[
            "add-field",
            ".",
            "flake.nix",
            "root",
            "cliAddedField",
            "\"cli value\"",
        ],
    );
    let added_id = field_id(&with_field, &["cliAddedField"]);
    let added_source = std::fs::read_to_string(dir.join("flake.nix")).unwrap();
    assert!(added_source.contains("cliAddedField = \"cli value\";"));

    let removed = run_cli(&dir, &["delete-field", ".", "flake.nix", &added_id]);
    assert!(removed["nodes"].as_array().unwrap().iter().all(|node| {
        node["attr_path"]
            .as_array()
            .map(|parts| !parts.iter().any(|part| part == "cliAddedField"))
            .unwrap_or(false)
    }));
    let after_delete = std::fs::read_to_string(dir.join("flake.nix")).unwrap();
    assert_eq!(after_delete, edited);

    let _ = std::fs::remove_dir_all(&dir);
}
