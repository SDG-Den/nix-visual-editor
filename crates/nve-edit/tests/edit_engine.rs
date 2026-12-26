use nve_edit::{ConflictInfo, LayoutCache, ViewLayout, Workspace, WorkspaceConfig};
use nve_model::{
    DocumentModel, ModelNode, CLASS_CONTAINER, CLASS_EXPRESSION, KIND_LITERAL_ATTRSET,
    KIND_VIRTUAL_CONTAINER,
};
use nve_syntax::content_hash;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempRepo {
    base: PathBuf,
    root: PathBuf,
}

impl TempRepo {
    fn new() -> Self {
        let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!(
            "nve-edit-test-{}-{}-{}",
            std::process::id(),
            nanos,
            counter
        ));
        let root = base.join("repo");
        fs::create_dir_all(&root).unwrap();
        Self { base, root }
    }

    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, content).unwrap();
        path
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.root.join(rel)).unwrap()
    }

    fn workspace(&self) -> Workspace {
        Workspace::with_config(
            &self.root,
            WorkspaceConfig {
                debounce_ms: 0,
                cache_dir: None,
                journal_dir: Some(self.base.join("journal")),
            },
        )
    }

    fn workspace_with(&self, config: WorkspaceConfig) -> Workspace {
        Workspace::with_config(&self.root, config)
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn find_field<'a>(model: &'a DocumentModel, path: &[&str]) -> &'a ModelNode {
    let matches = model.fields_by_path(path);
    if let Some(node) = matches.first() {
        return node;
    }
    let summary = model
        .nodes
        .iter()
        .map(|node| format!("{}:{}:{:?}", node.id, node.kind, node.attr_path))
        .collect::<Vec<_>>()
        .join(", ");
    panic!("field {:?} not found; nodes: {summary}", path);
}

fn find_container<'a>(
    model: &'a DocumentModel,
    path: &[&str],
    kind: Option<&str>,
) -> &'a ModelNode {
    if let Some(node) = model.containers_by_path(path, kind).first() {
        return node;
    }
    let summary = model
        .nodes
        .iter()
        .filter(|node| node.class == CLASS_CONTAINER)
        .map(|node| format!("{}:{}:{:?}", node.id, node.kind, node.attr_path))
        .collect::<Vec<_>>()
        .join(", ");
    panic!("container {:?} not found; containers: {summary}", path);
}

fn find_list(model: &DocumentModel) -> ModelNode {
    model
        .nodes
        .iter()
        .find(|node| node.class == CLASS_EXPRESSION && node.kind == "list")
        .cloned()
        .unwrap_or_else(|| panic!("list node not found in {:?}", model.nodes))
}

fn list_item_texts(model: &DocumentModel, list_id: &str, source: &str) -> Vec<String> {
    let list = model.node(list_id).expect("list node");
    list.children
        .iter()
        .filter_map(|id| model.node(id))
        .map(|item| {
            source
                .get(item.span.start..item.span.end)
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

fn snapshot_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap())
            .collect();
        entries.sort_by_key(|entry| entry.path());
        for entry in entries {
            let path = entry.path();
            let file_type = entry.file_type().unwrap();
            if file_type.is_dir() {
                walk(base, &path, out);
            } else if file_type.is_file() {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

const SRC: &str = r#"{
  # greeting
  greeting = "hello";
  count = 1;
  inputs = [
    # first item
    "nixpkgs"
    "flake-utils"
  ];
  nested = {
    alpha = true;
    beta = "old";
  };
  flat.one.two = 3;
}
"#;

#[test]
fn edit_field_is_minimal_and_roundtrips_through_undo_redo() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    let base_hash = model.hash.clone();
    let field = find_field(&model, &["greeting"]).clone();
    let updated = ws
        .edit_field("test.nix", &base_hash, &field.id, "\"world\"")
        .unwrap();
    let expected = SRC.replacen("\"hello\"", "\"world\"", 1);
    assert_eq!(repo.read("test.nix"), expected);
    assert_eq!(updated.source, expected);
    assert_eq!(repo.read("test.nix"), expected);
    assert_eq!(ws.model("test.nix").unwrap().source, expected);
    assert!(ws
        .edit_field("test.nix", &base_hash, &field.id, "\"again\"")
        .is_err());
    assert!(ws
        .edit_field("test.nix", &updated.hash, &field.id, "  ")
        .is_err());
    assert!(ws
        .edit_field("test.nix", &updated.hash, "missing-id", "1")
        .is_err());

    let undone = ws.undo("test.nix").unwrap();
    assert_eq!(undone.source, SRC);
    assert_eq!(repo.read("test.nix"), SRC);
    assert!(ws.undo("test.nix").is_err());

    let redone = ws.redo("test.nix").unwrap();
    assert_eq!(redone.source, expected);
    assert_eq!(repo.read("test.nix"), expected);
    assert!(ws.redo("test.nix").is_err());
}

#[test]
fn add_delete_rename_fields_and_containers() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    assert_eq!(model.hash, content_hash(SRC));
    let root_id = model.root.clone();

    let added = ws
        .add_field("test.nix", &model.hash, &root_id, "extra", "42")
        .unwrap();
    assert!(find_field(&added, &["extra"]).value_text.as_deref() == Some("42"));
    assert!(ws
        .add_field("test.nix", &added.hash, &root_id, "extra", "1")
        .is_err());
    assert!(ws
        .add_field("test.nix", &added.hash, &root_id, "bad name", "1")
        .is_err());
    assert!(ws
        .add_field("test.nix", &added.hash, &root_id, "a.${x}", "1")
        .is_err());
    assert!(ws
        .add_field("test.nix", &added.hash, &root_id, "flat.one.two", "9")
        .is_err());
    assert!(ws
        .add_field("test.nix", &added.hash, &root_id, "nested.alpha", "false")
        .is_err());

    let nested = find_container(&added, &["nested"], Some(KIND_LITERAL_ATTRSET)).clone();
    let nested_added = ws
        .add_field("test.nix", &added.hash, &nested.id, "gamma", "\"g\"")
        .unwrap();
    assert!(
        find_field(&nested_added, &["nested", "gamma"])
            .value_text
            .as_deref()
            == Some("\"g\"")
    );

    let count = find_field(&nested_added, &["count"]).clone();
    let renamed = ws
        .rename_field("test.nix", &nested_added.hash, &count.id, "number")
        .unwrap();
    assert!(find_field(&renamed, &["number"]).value_text.as_deref() == Some("1"));
    let greeting = find_field(&renamed, &["greeting"]).clone();
    assert!(ws
        .rename_field("test.nix", &renamed.hash, &greeting.id, "number")
        .is_err());
    assert!(ws
        .rename_field("test.nix", &renamed.hash, &greeting.id, "bad name")
        .is_err());

    let deleted = ws
        .delete_field("test.nix", &renamed.hash, &greeting.id, true)
        .unwrap();
    assert!(!deleted.source.contains("greeting"));
    assert!(!deleted.source.contains("# greeting"));
    let nested_now = find_container(&deleted, &["nested"], Some(KIND_LITERAL_ATTRSET)).clone();
    let without_nested = ws
        .delete_field("test.nix", &deleted.hash, &nested_now.id, false)
        .unwrap();
    assert!(!without_nested.source.contains("nested = {"));
    assert!(!without_nested.source.contains("gamma"));

    let inline = TempRepo::new();
    inline.write("inline.nix", "{ a = 1; b = 2; }\n");
    let mut ws_inline = inline.workspace();
    let model = ws_inline.model("inline.nix").unwrap();
    let a = find_field(&model, &["a"]).clone();
    let after = ws_inline
        .delete_field("inline.nix", &model.hash, &a.id, false)
        .unwrap();
    assert!(find_field(&after, &["b"]).value_text.as_deref() == Some("2"));
    assert_eq!(inline.read("inline.nix"), "{ b = 2; }\n");
}

#[test]
fn list_add_remove_reorder_and_inline_list() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    let list = find_list(&model);
    let added = ws
        .add_list_item("test.nix", &model.hash, &list.id, "\"extra\"")
        .unwrap();
    let list_after_add = find_list(&added);
    let items = list_item_texts(&added, &list_after_add.id, &added.source);
    assert_eq!(items.len(), 3);
    assert!(items.contains(&"\"extra\"".to_string()));
    assert!(added.source.contains("# first item"));

    let first_id = added
        .node(&list_after_add.id)
        .unwrap()
        .children
        .first()
        .unwrap()
        .clone();
    let removed = ws
        .remove_list_item("test.nix", &added.hash, &first_id)
        .unwrap();
    assert!(!removed.source.contains("# first item"));
    let list_after_remove = find_list(&removed);
    let items = list_item_texts(&removed, &list_after_remove.id, &removed.source);
    assert_eq!(items.len(), 2);
    assert!(items.contains(&"\"flake-utils\"".to_string()));
    assert!(items.contains(&"\"extra\"".to_string()));

    let reorder_repo = TempRepo::new();
    reorder_repo.write(
        "list.nix",
        "{\n  xs = [\n    # comment a\n    \"a\"\n    # comment b\n    \"b\"\n  ];\n}\n",
    );
    let mut ws2 = reorder_repo.workspace();
    let model2 = ws2.model("list.nix").unwrap();
    let list2 = find_list(&model2);
    let reordered = ws2
        .reorder_list_item("list.nix", &model2.hash, &list2.id, 0, 1)
        .unwrap();
    let list2_after = find_list(&reordered);
    assert_eq!(
        list_item_texts(&reordered, &list2_after.id, &reordered.source),
        vec!["\"b\"".to_string(), "\"a\"".to_string()]
    );
    let comment_a = reordered.source.find("# comment a").unwrap();
    let comment_b = reordered.source.find("# comment b").unwrap();
    let text_b = reordered.source.find("\"b\"").unwrap();
    let text_a = reordered.source.rfind("\"a\"").unwrap();
    assert!(comment_b < text_b);
    assert!(text_b < comment_a);
    assert!(comment_a < text_a);
    assert!(ws2
        .reorder_list_item("list.nix", &reordered.hash, &list2_after.id, 0, 9)
        .is_err());

    let inline_repo = TempRepo::new();
    inline_repo.write("inline.nix", "{ xs = [ 1 2 ]; }\n");
    let mut ws3 = inline_repo.workspace();
    let model3 = ws3.model("inline.nix").unwrap();
    let list3 = find_list(&model3);
    let added3 = ws3
        .add_list_item("inline.nix", &model3.hash, &list3.id, "3")
        .unwrap();
    let list3_added = find_list(&added3);
    assert_eq!(
        list_item_texts(&added3, &list3_added.id, &added3.source),
        vec!["1".to_string(), "2".to_string(), "3".to_string()]
    );
    let item3 = added3
        .node(&list3_added.id)
        .unwrap()
        .children
        .first()
        .unwrap()
        .clone();
    let removed3 = ws3
        .remove_list_item("inline.nix", &added3.hash, &item3)
        .unwrap();
    let list3_removed = find_list(&removed3);
    assert_eq!(
        list_item_texts(&removed3, &list3_removed.id, &removed3.source),
        vec!["2".to_string(), "3".to_string()]
    );
}

#[test]
fn comments_set_add_delete_and_eligibility() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    let count = find_field(&model, &["count"]).clone();
    assert!(count.comment_anchor.is_some());

    let commented = ws
        .set_comment(
            "test.nix",
            &model.hash,
            &count.id,
            "first line\n# second line",
        )
        .unwrap();
    assert!(commented
        .source
        .contains("  # first line\n  # second line\n  count = 1;"));
    let added = ws
        .add_comment("test.nix", &commented.hash, &count.id, "third")
        .unwrap();
    assert!(added.source.contains("  # third\n  count = 1;"));
    let deleted = ws
        .delete_comment("test.nix", &added.hash, &count.id)
        .unwrap();
    assert!(!deleted.source.contains("# first line"));
    assert!(!deleted.source.contains("# third"));
    assert!(ws
        .delete_comment("test.nix", &deleted.hash, &count.id)
        .is_err());

    let virtual_node = model
        .nodes
        .iter()
        .find(|node| node.kind == KIND_VIRTUAL_CONTAINER)
        .cloned();
    if let Some(virtual_node) = virtual_node {
        assert!(ws
            .set_comment("test.nix", &deleted.hash, &virtual_node.id, "not allowed")
            .is_err());
    }
    assert!(ws
        .set_comment("test.nix", &deleted.hash, "missing", "x")
        .is_err());
}

#[test]
fn flat_and_nested_conversions_preserve_values_and_comments() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    let flat = find_field(&model, &["flat", "one", "two"]).clone();
    let with_comment = ws
        .set_comment("test.nix", &model.hash, &flat.id, "flat note")
        .unwrap();
    let flat = find_field(&with_comment, &["flat", "one", "two"]).clone();
    let nested = ws
        .convert_flat_to_nested("test.nix", &with_comment.hash, &flat.id)
        .unwrap();
    assert!(nested.source.contains("# flat note"));
    assert!(nested.source.contains("flat = {"));
    assert!(nested.source.contains("one = {"));
    assert!(nested.source.contains("two = 3;"));
    let flat_container = find_container(&nested, &["flat"], Some(KIND_LITERAL_ATTRSET)).clone();
    let flattened = ws
        .convert_nested_to_flat("test.nix", &nested.hash, &flat_container.id)
        .unwrap();
    assert!(flattened.source.contains("# flat note"));
    assert!(flattened.source.contains("flat.one.two = 3;"));
    assert!(!flattened.source.contains("flat = {"));

    let alpha = find_field(&flattened, &["nested", "alpha"]).clone();
    let with_alpha_comment = ws
        .set_comment("test.nix", &flattened.hash, &alpha.id, "alpha note")
        .unwrap();
    let nested_container =
        find_container(&with_alpha_comment, &["nested"], Some(KIND_LITERAL_ATTRSET)).clone();
    let flattened_nested = ws
        .convert_nested_to_flat("test.nix", &with_alpha_comment.hash, &nested_container.id)
        .unwrap();
    assert!(flattened_nested.source.contains("# alpha note"));
    assert!(flattened_nested.source.contains("nested.alpha = true;"));
    assert!(flattened_nested.source.contains("nested.beta = \"old\";"));
    assert!(!flattened_nested.source.contains("nested = {"));

    let root_id = flattened_nested.root.clone();
    assert!(ws
        .convert_nested_to_flat("test.nix", &flattened_nested.hash, &root_id)
        .is_err());
    let maybe_virtual = flattened_nested
        .nodes
        .iter()
        .find(|node| node.kind == KIND_VIRTUAL_CONTAINER)
        .cloned();
    if let Some(virtual_node) = maybe_virtual {
        assert!(ws
            .convert_nested_to_flat("test.nix", &flattened_nested.hash, &virtual_node.id)
            .is_err());
    }
}

#[test]
fn undo_redo_restore_exact_bytes_and_comments_and_clear_redo() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    let count = find_field(&model, &["count"]).clone();

    let step1 = ws
        .set_comment("test.nix", &model.hash, &count.id, "counter note")
        .unwrap();
    let step2 = ws
        .edit_field("test.nix", &step1.hash, &count.id, "2")
        .unwrap();
    let greeting = find_field(&step2, &["greeting"]).clone();
    let step3 = ws
        .rename_field("test.nix", &step2.hash, &greeting.id, "title")
        .unwrap();
    assert_eq!(ws.pending(), Vec::<String>::new());

    let undo3 = ws.undo("test.nix").unwrap();
    assert_eq!(undo3.source, step2.source);
    assert_eq!(repo.read("test.nix"), step2.source);
    let undo2 = ws.undo("test.nix").unwrap();
    assert_eq!(undo2.source, step1.source);
    let undo1 = ws.undo("test.nix").unwrap();
    assert_eq!(undo1.source, SRC);
    assert_eq!(repo.read("test.nix"), SRC);

    let redo1 = ws.redo("test.nix").unwrap();
    assert_eq!(redo1.source, step1.source);
    let redo2 = ws.redo("test.nix").unwrap();
    assert_eq!(redo2.source, step2.source);
    let redo3 = ws.redo("test.nix").unwrap();
    assert_eq!(redo3.source, step3.source);
    assert_eq!(repo.read("test.nix"), step3.source);

    ws.undo("test.nix").unwrap();
    let count_now = find_field(&ws.model("test.nix").unwrap(), &["count"]).clone();
    let branch_hash = ws.model("test.nix").unwrap().hash;
    let branched = ws
        .edit_field("test.nix", &branch_hash, &count_now.id, "9")
        .unwrap();
    assert!(branched.source.contains("count = 9;"));
    assert!(ws.redo("test.nix").is_err());
}

#[test]
fn base_hash_and_external_edit_conflicts() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    let field = find_field(&model, &["greeting"]).clone();
    assert!(ws
        .edit_field("test.nix", "not-the-hash", &field.id, "\"x\"")
        .is_err());
    assert!(ws.conflicts().is_empty());

    let external = SRC.replacen("\"hello\"", "\"external\"", 1);
    fs::write(repo.root.join("test.nix"), &external).unwrap();
    let changes = ws.poll_external();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].file, "test.nix");
    assert_eq!(changes[0].kind, "modified");
    assert_eq!(changes[0].disk_hash, content_hash(&external));
    assert_eq!(
        changes[0].expected_hash.as_deref(),
        Some(model.hash.as_str())
    );
    let conflicts: Vec<ConflictInfo> = ws.conflicts();
    assert_eq!(conflicts.len(), 1);
    let err = ws
        .edit_field("test.nix", &model.hash, &field.id, "\"new\"")
        .unwrap_err();
    assert!(err.contains("file changed on disk"), "{err}");
    assert_eq!(repo.read("test.nix"), external);

    let reloaded = ws.reload("test.nix").unwrap();
    assert_eq!(reloaded.source, external);
    assert!(ws.conflicts().is_empty());
    let greeting = find_field(&reloaded, &["greeting"]).clone();
    ws.edit_field("test.nix", &reloaded.hash, &greeting.id, "\"ok\"")
        .unwrap();
    assert_eq!(
        repo.read("test.nix"),
        external.replacen("\"external\"", "\"ok\"", 1)
    );

    fs::remove_file(repo.root.join("test.nix")).unwrap();
    let changes = ws.poll_external();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].kind, "deleted");
    assert!(ws.conflicts()[0].message.contains("deleted"));
    ws.reload("test.nix").unwrap_err();
}

#[test]
fn debounce_tick_flush_pending_and_journal_cleanup() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let mut ws = repo.workspace_with(WorkspaceConfig {
        debounce_ms: 30,
        cache_dir: None,
        journal_dir: Some(repo.base.join("journal")),
    });
    let model = ws.model("test.nix").unwrap();
    let field = find_field(&model, &["greeting"]).clone();
    let first = ws
        .edit_field("test.nix", &model.hash, &field.id, "\"one\"")
        .unwrap();
    assert_eq!(ws.pending(), vec!["test.nix".to_string()]);
    assert_eq!(repo.read("test.nix"), SRC);
    assert_eq!(first.source, SRC.replacen("\"hello\"", "\"one\"", 1));
    assert!(repo
        .base
        .join("journal")
        .read_dir()
        .unwrap()
        .next()
        .is_some());

    let second = ws
        .edit_field("test.nix", &first.hash, &field.id, "\"two\"")
        .unwrap();
    assert_eq!(repo.read("test.nix"), SRC);
    assert_eq!(second.source, SRC.replacen("\"hello\"", "\"two\"", 1));
    assert!(ws.tick().unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(45));
    assert_eq!(ws.tick().unwrap(), vec!["test.nix".to_string()]);
    assert!(ws.pending().is_empty());
    assert_eq!(repo.read("test.nix"), second.source);
    assert!(repo
        .base
        .join("journal")
        .read_dir()
        .unwrap()
        .next()
        .is_none());
    assert!(ws.poll_external().is_empty());

    let third = ws
        .edit_field("test.nix", &second.hash, &field.id, "\"three\"")
        .unwrap();
    assert_eq!(ws.pending(), vec!["test.nix".to_string()]);
    assert_eq!(ws.flush().unwrap(), vec!["test.nix".to_string()]);
    assert_eq!(repo.read("test.nix"), third.source);
    assert!(ws.poll_external().is_empty());
}

#[test]
fn journal_recovery_applies_or_records_conflicts() {
    let repo = TempRepo::new();
    repo.write("test.nix", SRC);
    let config = WorkspaceConfig {
        debounce_ms: 60_000,
        cache_dir: None,
        journal_dir: Some(repo.base.join("journal")),
    };
    let mut ws = repo.workspace_with(config.clone());
    let model = ws.model("test.nix").unwrap();
    let field = find_field(&model, &["greeting"]).clone();
    let edited = ws
        .edit_field("test.nix", &model.hash, &field.id, "\"recovered\"")
        .unwrap();
    assert_eq!(repo.read("test.nix"), SRC);
    drop(ws);

    let mut recovered_ws = repo.workspace_with(config.clone());
    let recovered = recovered_ws.recover_journal().unwrap();
    assert_eq!(recovered, vec!["test.nix".to_string()]);
    assert_eq!(repo.read("test.nix"), edited.source);
    assert!(repo
        .base
        .join("journal")
        .read_dir()
        .unwrap()
        .next()
        .is_none());
    let model = recovered_ws.model("test.nix").unwrap();
    assert_eq!(model.source, edited.source);

    let mut ws2 = repo.workspace_with(config.clone());
    let field2 = find_field(&ws2.model("test.nix").unwrap(), &["greeting"]).clone();
    let base2 = ws2.model("test.nix").unwrap().hash;
    ws2.edit_field("test.nix", &base2, &field2.id, "\"stale\"")
        .unwrap();
    drop(ws2);
    let disk_external = edited.source.replacen("\"recovered\"", "\"external\"", 1);
    fs::write(repo.root.join("test.nix"), &disk_external).unwrap();
    let mut conflict_ws = repo.workspace_with(config.clone());
    let recovered = conflict_ws.recover_journal().unwrap();
    assert!(recovered.is_empty());
    assert_eq!(repo.read("test.nix"), disk_external);
    assert_eq!(conflict_ws.conflicts().len(), 1);
    assert!(conflict_ws.conflicts()[0]
        .message
        .contains("journal recovery conflict"));
    assert!(repo
        .base
        .join("journal")
        .read_dir()
        .unwrap()
        .next()
        .is_some());
}

#[test]
fn layout_cache_stays_outside_repo_and_roundtrips() {
    let repo = TempRepo::new();
    repo.write("a.nix", "{ a = 1; }\n");
    let before = snapshot_tree(&repo.root);
    let cache_root = repo.base.join("cache");
    let cache = LayoutCache::new(&repo.root, Some(cache_root.clone()));
    assert!(cache.path().starts_with(&cache_root));
    assert!(!cache.path().starts_with(&repo.root));
    let layout = ViewLayout {
        last_file: Some("a.nix".to_string()),
        last_tab: Some("structural".to_string()),
        selected_id: Some("field".to_string()),
        expanded: vec!["root".to_string()],
        window_width: Some(1200),
        window_height: Some(800),
    };
    cache.save(&layout).unwrap();
    let loaded = cache.load();
    assert_eq!(loaded.last_file, layout.last_file);
    assert_eq!(loaded.last_tab, layout.last_tab);
    assert_eq!(loaded.expanded, layout.expanded);
    assert_eq!(loaded.window_width, layout.window_width);
    assert_eq!(snapshot_tree(&repo.root), before);

    let inside_cache = LayoutCache::new(&repo.root, Some(repo.root.join(".cache")));
    assert!(!inside_cache.path().starts_with(&repo.root));
    let mut ws = repo.workspace_with(WorkspaceConfig {
        debounce_ms: 0,
        cache_dir: Some(repo.root.join(".cache")),
        journal_dir: Some(repo.base.join("journal")),
    });
    assert!(!ws.layout_cache().path().starts_with(&repo.root));
    ws.model("a.nix").unwrap();
    assert_eq!(snapshot_tree(&repo.root), before);
}

#[test]
fn raw_edit_preview_and_path_safety() {
    let repo = TempRepo::new();
    repo.write("test.nix", "{ a = 1; }\n");
    let mut ws = repo.workspace();
    let model = ws.model("test.nix").unwrap();
    let replacement = "{ a = 2; }\n";
    let preview = ws
        .preview_update("test.nix", replacement, "change a")
        .unwrap();
    assert_eq!(preview.before, "{ a = 1; }\n");
    assert_eq!(preview.after, replacement);
    assert!(preview.diff.contains("--- a/test.nix"));
    assert!(preview.diff.contains("-{ a = 1; }"));
    assert!(preview.diff.contains("+{ a = 2; }"));

    let raw = ws.edit_raw("test.nix", &model.hash, replacement).unwrap();
    assert_eq!(raw.source, replacement);
    assert_eq!(repo.read("test.nix"), replacement);
    let undone = ws.undo("test.nix").unwrap();
    assert_eq!(undone.source, "{ a = 1; }\n");

    let outside = repo.base.join("outside.nix");
    assert!(ws.edit_raw("../outside.nix", &model.hash, "pwned").is_err());
    assert!(!outside.exists());
    assert!(ws
        .edit_raw("/tmp/nve-escape.nix", &model.hash, "pwned")
        .is_err());
    assert!(!Path::new("/tmp/nve-escape.nix").exists());
    assert!(ws.model("../outside.nix").is_err());

    repo.write(".env", "SECRET=1\n");
    repo.write("secrets.nix", "{ token = \"secret\"; }\n");
    assert!(ws.model(".env").is_err());
    assert!(ws.model("secrets.nix").is_err());
}

#[test]
fn list_files_skips_hidden_build_symlink_and_secret_paths() {
    let repo = TempRepo::new();
    repo.write("zeta.nix", "{}\n");
    repo.write("nested/b.nix", "{}\n");
    repo.write("flake.lock", "{}\n");
    repo.write(".hidden/c.nix", "{}\n");
    repo.write("target/d.nix", "{}\n");
    repo.write("node_modules/e.nix", "{}\n");
    repo.write("result/f.nix", "{}\n");
    repo.write(".env", "SECRET=1\n");
    repo.write("secret.nix", "{}\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(repo.root.join("zeta.nix"), repo.root.join("linked.nix")).unwrap();
    }
    let mut ws = repo.workspace();
    let files = ws.list_files().unwrap();
    assert_eq!(
        files,
        vec![
            "flake.lock".to_string(),
            "nested/b.nix".to_string(),
            "zeta.nix".to_string()
        ]
    );
    let lock_error = ws.model("flake.lock").unwrap_err();
    assert!(
        lock_error.contains("not a Nix source file"),
        "unexpected lock model error: {lock_error}"
    );
}

#[test]
fn own_flake_fixture_edit_and_permissions() {
    let repo = TempRepo::new();
    let flake = include_str!("../../../flake.nix");
    let path = repo.write("flake.nix", flake);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let files_before = snapshot_tree(&repo.root);
    let mut ws = repo.workspace();
    let model = ws.model("flake.nix").unwrap();
    assert_eq!(snapshot_tree(&repo.root), files_before);
    let description = find_field(&model, &["description"]).clone();
    let updated = ws
        .edit_field(
            "flake.nix",
            &model.hash,
            &description.id,
            "\"Nix Visual Editor: updated description\"",
        )
        .unwrap();
    assert_eq!(
        updated.source,
        flake.replacen(
            "Nix Visual Editor: a visual code editor for Nix",
            "Nix Visual Editor: updated description",
            1
        )
    );
    let on_disk = repo.read("flake.nix");
    assert_eq!(on_disk, updated.source);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let leftovers: Vec<_> = fs::read_dir(&repo.root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .filter(|name| name.starts_with(".nve-tmp"))
        .collect();
    assert!(leftovers.is_empty());
}
