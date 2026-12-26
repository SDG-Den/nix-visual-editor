use nve_model::{ActionResult, ActionSpec, DocumentModel, EffectDomain};
use std::path::Path;

pub mod actions;
pub mod eval;
mod flake;
pub mod lock;
pub mod nixd;
pub mod overview;
pub mod schema;
mod util;

pub use actions::{ActionRunner, ProcessOutput, ProcessRunner, RealRunner};
pub use eval::{EvaluationPolicy, EvaluationRequest, EvaluationService};
pub use lock::lock_graph;
pub use nixd::{NixdDiagnostic, NixdService, NixdStatus};
pub use overview::file_overview;
pub use schema::{Catalog, SchemaRuntime};

pub fn list_files(root: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    walk_files(root, root, &mut files)?;
    files.sort();
    files.dedup();
    Ok(files)
}

fn walk_files(root: &Path, dir: &Path, files: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|err| format!("read {}: {err}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("read entry in {}: {err}", dir.display()))?;
        let file_type = entry
            .file_type()
            .map_err(|err| format!("file type {}: {err}", entry.path().display()))?;
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if file_type.is_dir() {
            if util::is_skipped_dir(&name) {
                continue;
            }
            walk_files(root, &entry.path(), files)?;
        } else if file_type.is_file() && (name == "flake.lock" || name.ends_with(".nix")) {
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|err| format!("relative path {}: {err}", path.display()))?;
            let relative = relative.to_string_lossy().replace('\\', "/");
            files.push(relative);
        }
    }
    Ok(())
}

pub fn enrich_model(schema: &SchemaRuntime, model: &mut DocumentModel) {
    schema.enrich(model);
}

pub fn default_action_specs(root: &Path) -> Vec<ActionSpec> {
    ActionRunner::new(root).specs()
}

pub fn run_action(root: &Path, action_id: &str, confirmed: bool) -> Result<ActionResult, String> {
    ActionRunner::new(root).run(action_id, confirmed)
}

pub fn equal_effect_domains(left: &[EffectDomain], right: &[EffectDomain]) -> bool {
    left == right
}

pub fn evaluation_placeholder(_request: &EvaluationRequest) -> Option<ActionResult> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::{ProcessOutput, ProcessRunner};
    use crate::util::unique_temp_dir;
    use nve_model::{DocumentModel, FieldDescriptor, ModelNode, Span};
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    struct FakeRunner {
        calls: Mutex<Vec<(String, Vec<String>, PathBuf)>>,
        handler: Box<dyn Fn(&str, &[String], &Path) -> Result<ProcessOutput, String> + Send + Sync>,
    }

    impl FakeRunner {
        fn new(
            handler: impl Fn(&str, &[String], &Path) -> Result<ProcessOutput, String>
                + Send
                + Sync
                + 'static,
        ) -> Arc<Self> {
            Arc::new(Self {
                calls: Mutex::new(Vec::new()),
                handler: Box::new(handler),
            })
        }

        fn calls(&self) -> Vec<(String, Vec<String>, PathBuf)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl ProcessRunner for FakeRunner {
        fn run(
            &self,
            program: &str,
            args: &[String],
            cwd: &Path,
            _env: &[(String, String)],
            _timeout_ms: Option<u64>,
        ) -> Result<ProcessOutput, String> {
            self.calls.lock().unwrap().push((
                program.to_string(),
                args.to_vec(),
                cwd.to_path_buf(),
            ));
            (self.handler)(program, args, cwd)
        }
    }

    fn temp_repo(name: &str) -> PathBuf {
        let dir = unique_temp_dir(&format!("nve-tooling-test-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(root: &Path, rel: &str, content: &str) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    fn ok_output(stdout: &str) -> ProcessOutput {
        ProcessOutput {
            exit_code: Some(0),
            stdout: stdout.to_string(),
            stderr: String::new(),
            timed_out: false,
        }
    }

    #[test]
    fn list_files_skips_hidden_and_build_dirs() {
        let root = temp_repo("list");
        write_file(&root, "flake.nix", "{ }");
        write_file(&root, "flake.lock", "{}");
        write_file(&root, "nix/module.nix", "{ }");
        write_file(&root, "nix/notes.txt", "not nix");
        write_file(&root, ".git/config.nix", "{ }");
        write_file(&root, "target/debug.nix", "{ }");
        write_file(&root, ".hidden/secret.nix", "{ }");
        write_file(&root, "node_modules/pkg/default.nix", "{ }");
        let files = list_files(&root).unwrap();
        assert_eq!(
            files,
            vec![
                "flake.lock".to_string(),
                "flake.nix".to_string(),
                "nix/module.nix".to_string()
            ]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn lock_graph_own_repo_is_current() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let graph = lock_graph(&root).unwrap();
        assert_eq!(graph.version, Some(7));
        assert_eq!(graph.root.as_deref(), Some("root"));
        assert_eq!(graph.freshness.state, "current");
        let nixpkgs = graph
            .nodes
            .iter()
            .find(|node| node.label == "nixpkgs")
            .unwrap();
        assert_eq!(nixpkgs.freshness.as_deref(), Some("current"));
        assert!(nixpkgs.original.is_some());
        assert!(nixpkgs.locked.is_some());
        assert!(graph
            .edges
            .iter()
            .any(|edge| edge.id == "lock:root:nixpkgs" && edge.kind == "lock_input"));
    }

    #[test]
    fn lock_graph_detects_source_changes_and_missing_lock() {
        let root = temp_repo("lock-change");
        write_file(
            &root,
            "flake.nix",
            r#"{ inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-24.11"; outputs = _: {}; }"#,
        );
        write_file(
            &root,
            "flake.lock",
            r#"{
              "nodes": {
                "nixpkgs": {
                  "locked": {"owner":"NixOS","repo":"nixpkgs","rev":"abc","type":"github"},
                  "original": {"owner":"NixOS","ref":"nixos-unstable","repo":"nixpkgs","type":"github"}
                },
                "root": {"inputs": {"nixpkgs": "nixpkgs"}}
              },
              "root": "root",
              "version": 7
            }"#,
        );
        let graph = lock_graph(&root).unwrap();
        assert_eq!(graph.freshness.state, "source_changed");
        let nixpkgs = graph
            .nodes
            .iter()
            .find(|node| node.label == "nixpkgs")
            .unwrap();
        assert_eq!(nixpkgs.freshness.as_deref(), Some("source_changed"));
        assert!(!nixpkgs.evidence.is_empty());

        let missing = temp_repo("lock-missing");
        let graph = lock_graph(&missing).unwrap();
        assert_eq!(graph.freshness.state, "unknown");
        assert!(!graph.diagnostics.is_empty());
        assert!(graph.raw.is_empty());

        let invalid = temp_repo("lock-invalid");
        write_file(&invalid, "flake.lock", "{ not json");
        let graph = lock_graph(&invalid).unwrap();
        assert_eq!(graph.raw, "{ not json");
        assert!(!graph.diagnostics.is_empty());
        assert_eq!(graph.freshness.state, "unknown");

        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(missing);
        let _ = std::fs::remove_dir_all(invalid);
    }

    #[test]
    fn lock_graph_flattens_follows_and_unsupported_versions() {
        let root = temp_repo("lock-follows");
        write_file(
            &root,
            "flake.lock",
            r#"{
              "nodes": {
                "root": {"inputs": {"a": "a", "b": {"follows": "a/nixpkgs"}}},
                "a": {"inputs": {"nixpkgs": ["nixpkgs"]}, "locked": {"type":"path","path":"."}}
              },
              "root": "root",
              "version": 9
            }"#,
        );
        let graph = lock_graph(&root).unwrap();
        assert_eq!(graph.version, Some(9));
        assert_eq!(graph.meta.state, nve_model::FactState::Partial);
        assert!(!graph.diagnostics.is_empty());
        let root_node = graph
            .nodes
            .iter()
            .find(|node| node.label == "root")
            .unwrap();
        assert!(root_node.inputs.contains(&"a".to_string()));
        assert!(root_node.inputs.contains(&"nixpkgs".to_string()));
        let follows_edge = graph
            .edges
            .iter()
            .find(|edge| edge.id == "lock:root:b")
            .unwrap();
        assert!(follows_edge.follows);
        assert_eq!(follows_edge.target, "lock:nixpkgs");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn overview_finds_imports_paths_modules_and_external_inputs() {
        let root = temp_repo("overview");
        write_file(
            &root,
            "flake.nix",
            r#"{
              inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
              inputs.extra.url = "github:foo/bar";
              outputs = { self, nixpkgs }: {
                packages = import ./package.nix { };
                module = import ./nix/module.nix;
                missing = import ./nix/missing.nix;
              };
            }"#,
        );
        write_file(
            &root,
            "flake.lock",
            r#"{
              "nodes": {
                "nixpkgs": {
                  "locked": {"owner":"NixOS","repo":"nixpkgs","rev":"abc","type":"github"},
                  "original": {"owner":"NixOS","ref":"nixos-unstable","repo":"nixpkgs","type":"github"}
                },
                "root": {"inputs": {"nixpkgs": "nixpkgs"}}
              },
              "root": "root",
              "version": 7
            }"#,
        );
        write_file(&root, "package.nix", "{ }: { }");
        write_file(
            &root,
            "nix/module.nix",
            r#"{ ... }: {
              imports = [ ./other.nix ];
              value = ../package.nix;
            }"#,
        );
        write_file(&root, "nix/other.nix", "{ }");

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
            .any(|node| node.id == "lock:nixpkgs" && node.kind == "lock_node"));
        assert!(overview
            .nodes
            .iter()
            .any(|node| node.id == "input:extra" && node.kind == "external_input"));
        assert!(overview.edges.iter().any(|edge| {
            edge.kind == "flake_input" && edge.target == "lock:nixpkgs" && !edge.unresolved
        }));
        assert!(overview.edges.iter().any(|edge| {
            edge.kind == "flake_input" && edge.target == "input:extra" && edge.unresolved
        }));
        assert!(overview.edges.iter().any(|edge| {
            edge.kind == "import"
                && edge.source == "flake.nix"
                && edge.target == "package.nix"
                && !edge.unresolved
                && edge.id.starts_with("import:flake.nix:")
        }));
        assert!(overview.edges.iter().any(|edge| {
            edge.kind == "import" && edge.target == "nix/missing.nix" && edge.unresolved
        }));
        assert!(overview.edges.iter().any(|edge| {
            edge.kind == "module_inclusion"
                && edge.source == "nix/module.nix"
                && edge.target == "nix/other.nix"
        }));
        assert!(overview.edges.iter().any(|edge| {
            edge.kind == "path_reference"
                && edge.source == "nix/module.nix"
                && edge.target == "package.nix"
        }));
        assert!(overview
            .edges
            .iter()
            .any(|edge| edge.kind == "lock_resolution" && edge.target == "lock:nixpkgs"));
        assert!(overview
            .edges
            .iter()
            .all(|edge| !edge.id.starts_with("path:") || !edge.target.is_empty()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn schema_enriches_fields_and_choices() {
        let schema = SchemaRuntime::load_builtin();
        assert!(!schema.version().is_empty());
        assert!(schema.catalog.systems.contains(&"x86_64-linux".to_string()));
        assert!(schema.catalog.lib_types.contains(&"submodule".to_string()));
        assert!(schema.catalog.builtins.contains(&"map".to_string()));

        let mut model = DocumentModel {
            file: "flake.nix".to_string(),
            root: "root".to_string(),
            nodes: vec![ModelNode {
                id: "root".to_string(),
                tags: vec!["flake_input:nixpkgs".to_string()],
                ..Default::default()
            }],
            ..Default::default()
        };
        let field = |id: &str, path: &[&str], name: &str, value: &str| ModelNode {
            id: id.to_string(),
            class: "field_row".to_string(),
            kind: "field_row".to_string(),
            name: Some(name.to_string()),
            attr_path: path.iter().map(|part| part.to_string()).collect(),
            value_text: Some(value.to_string()),
            descriptor: FieldDescriptor::default(),
            ..Default::default()
        };
        model
            .nodes
            .push(field("bool", &["enable"], "enable", "true"));
        model.nodes.push(field(
            "app_type",
            &["apps", "x86_64-linux", "default", "type"],
            "type",
            "\"app\"",
        ));
        model.nodes.push(field(
            "url",
            &["inputs", "nixpkgs", "url"],
            "url",
            "\"github:NixOS/nixpkgs/nixos-unstable\"",
        ));
        model.nodes.push(field(
            "follows",
            &["inputs", "foo", "follows"],
            "follows",
            "\"nixpkgs\"",
        ));
        model.nodes.push(field(
            "rev",
            &["inputs", "nixpkgs", "rev"],
            "rev",
            "\"abc\"",
        ));
        model.nodes.push(field(
            "system",
            &["packages", "system"],
            "system",
            "\"x86_64-linux\"",
        ));
        model.nodes.push(field(
            "option_type",
            &["options", "programs", "foo", "type"],
            "type",
            "lib.types.package",
        ));
        model.nodes.push(field(
            "package",
            &["options", "programs", "foo", "package"],
            "package",
            "pkgs.hello",
        ));
        model
            .nodes
            .push(field("path", &["src"], "src", "./package.nix"));
        model
            .nodes
            .push(field("list", &["imports"], "imports", "[ ./a.nix ]"));

        schema.enrich(&mut model);
        assert_eq!(model.schema_version.as_deref(), Some(schema.version()));
        let node = |id: &str| model.node(id).unwrap();
        assert_eq!(node("bool").descriptor.value_kind.as_deref(), Some("bool"));
        assert_eq!(
            node("bool").descriptor.selection_policy.as_deref(),
            Some("closed_enum")
        );
        assert_eq!(node("bool").descriptor.choices.len(), 2);
        assert_eq!(
            node("app_type").descriptor.value_kind.as_deref(),
            Some("enum")
        );
        assert_eq!(node("app_type").descriptor.choices[0].value, "app");
        assert_eq!(
            node("url").descriptor.value_kind.as_deref(),
            Some("flakeRef")
        );
        assert!(node("url").descriptor.raw_fallback);
        assert!(node("follows")
            .descriptor
            .choices
            .iter()
            .any(|choice| choice.value == "nixpkgs"));
        assert_eq!(node("rev").descriptor.value_kind.as_deref(), Some("hash"));
        assert_eq!(
            node("system").descriptor.value_kind.as_deref(),
            Some("systemString")
        );
        assert_eq!(
            node("option_type").descriptor.value_kind.as_deref(),
            Some("optionPath")
        );
        assert!(node("option_type")
            .descriptor
            .choices
            .iter()
            .any(|choice| choice.value == "lib.types.package"));
        assert_eq!(
            node("package").descriptor.value_kind.as_deref(),
            Some("packageRef")
        );
        assert_eq!(
            node("path").descriptor.selection_policy.as_deref(),
            Some("file_picker")
        );
        assert_eq!(node("list").descriptor.ordering.as_deref(), Some("ordered"));
        assert_eq!(
            node("bool").descriptor.schema_source.as_deref(),
            Some("part1")
        );
        assert_eq!(
            node("bool").descriptor.schema_version.as_deref(),
            Some(schema.version())
        );
    }

    #[test]
    fn actions_lock_preview_apply_and_stale_preview() {
        let root = temp_repo("actions-lock");
        let old_lock = "{\"version\":7,\"root\":\"root\",\"nodes\":{\"root\":{\"inputs\":{}}}}\n";
        let new_lock = "{\"version\":7,\"root\":\"root\",\"nodes\":{\"root\":{\"inputs\":{\"nixpkgs\":\"nixpkgs\"}}}}\n";
        write_file(&root, "flake.nix", "{ outputs = _: {}; }");
        write_file(&root, "flake.lock", old_lock);
        let runner = FakeRunner::new(move |program, args, cwd| {
            assert_eq!(program, "nix");
            assert_eq!(args, &["flake".to_string(), "update".to_string()]);
            std::fs::write(cwd.join("flake.lock"), new_lock).unwrap();
            Ok(ok_output("updated"))
        });
        let actions = ActionRunner::with_runner(root.clone(), runner.clone());
        let specs = actions.specs();
        assert_eq!(specs.len(), 5);
        let preview_spec = specs
            .iter()
            .find(|spec| spec.id == "lock_update_preview")
            .unwrap();
        assert!(!preview_spec.mutating);
        assert_eq!(preview_spec.confirmation, "none");
        assert!(preview_spec
            .effect_domains
            .iter()
            .any(|domain| domain.domain == "network"));
        let apply_spec = specs
            .iter()
            .find(|spec| spec.id == "lock_update_apply")
            .unwrap();
        assert!(apply_spec.mutating);
        assert_eq!(apply_spec.confirmation, "explicit");

        let preview = actions.run("lock_update_preview", false).unwrap();
        assert_eq!(preview.state, "success");
        assert!(preview.preview.as_deref().unwrap().contains("+"));
        assert_eq!(
            std::fs::read_to_string(root.join("flake.lock")).unwrap(),
            old_lock
        );
        assert_eq!(runner.calls().len(), 1);
        assert_ne!(runner.calls()[0].2, root);

        let blocked = actions.run("lock_update_apply", false).unwrap();
        assert_eq!(blocked.state, "blocked");
        assert!(!blocked.allowed);
        assert_eq!(
            std::fs::read_to_string(root.join("flake.lock")).unwrap(),
            old_lock
        );

        let applied = actions.run("lock_update_apply", true).unwrap();
        assert_eq!(applied.state, "success");
        assert_eq!(
            std::fs::read_to_string(root.join("flake.lock")).unwrap(),
            new_lock
        );

        // Stale preview is rejected.
        let preview = actions.run("lock_update_preview", false).unwrap();
        assert_eq!(preview.state, "success");
        write_file(
            &root,
            "flake.lock",
            "{\"version\":7,\"root\":\"root\",\"nodes\":{}}\n",
        );
        let stale = actions.run("lock_update_apply", true).unwrap();
        assert_eq!(stale.state, "blocked");
        assert!(stale.blocked_reason.unwrap().contains("stale"));
        assert_eq!(
            std::fs::read_to_string(root.join("flake.lock")).unwrap(),
            "{\"version\":7,\"root\":\"root\",\"nodes\":{}}\n"
        );
        assert!(actions.run("unknown_action", true).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn actions_check_build_and_flake_outputs_states() {
        let root = temp_repo("actions-simple");
        write_file(&root, "flake.nix", "{ }");
        let runner = FakeRunner::new(|program, args, _cwd| {
            assert_eq!(program, "nix");
            if args.first().map(String::as_str) == Some("flake")
                && args.get(1).map(String::as_str) == Some("show")
            {
                return Ok(ok_output("{\"packages\":{}}"));
            }
            if args.first().map(String::as_str) == Some("flake")
                && args.get(1).map(String::as_str) == Some("check")
            {
                return Ok(ProcessOutput {
                    exit_code: Some(1),
                    stdout: String::new(),
                    stderr: "check failed".to_string(),
                    timed_out: false,
                });
            }
            Ok(ok_output("built"))
        });
        let actions = ActionRunner::with_runner(root.clone(), runner.clone());
        let check = actions.run("nix_flake_check", false).unwrap();
        assert_eq!(check.state, "error");
        assert_eq!(check.exit_code, Some(1));
        assert!(check.stderr.contains("check failed"));
        let build = actions.run("build_package", false).unwrap();
        assert_eq!(build.state, "success");
        let calls = runner.calls();
        let build_call = calls
            .iter()
            .find(|(_, args, _)| args.first().map(String::as_str) == Some("build"))
            .unwrap();
        assert_eq!(
            build_call.1,
            vec![
                "build".to_string(),
                ".#packages.x86_64-linux.default".to_string(),
                "--no-link".to_string()
            ]
        );
        let outputs = actions.run("flake_outputs", false).unwrap();
        assert_eq!(outputs.state, "success");
        assert_eq!(outputs.derived.len(), 1);
        assert_eq!(outputs.derived[0].value, "{\"packages\":{}}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn evaluation_service_policy_and_runner() {
        let root = temp_repo("eval");
        write_file(&root, "flake.nix", "{ }");
        let runner = FakeRunner::new(|_program, _args, _cwd| Ok(ok_output("42")));
        let service = EvaluationService::with_runner(runner.clone());
        let blocked = service
            .evaluate(&EvaluationRequest {
                root: root.clone(),
                attr: Some("packages".to_string()),
                policy: EvaluationPolicy {
                    pure: true,
                    allow_ifd: true,
                    ..Default::default()
                },
                ..Default::default()
            })
            .unwrap();
        assert_eq!(blocked.state, "blocked");
        assert!(!blocked.allowed);
        assert!(runner.calls().is_empty());
        assert!(blocked
            .derived
            .iter()
            .any(|value| value.id == "evaluation_policy"));

        let result = service
            .evaluate(&EvaluationRequest {
                root: root.clone(),
                attr: Some("packages".to_string()),
                system: Some("x86_64-linux".to_string()),
                policy: EvaluationPolicy {
                    pure: true,
                    ..Default::default()
                },
                timeout_ms: Some(1000),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(result.state, "success");
        assert_eq!(result.stdout, "42");
        assert!(result
            .effect_domains
            .iter()
            .any(|domain| domain.domain == "evaluation"));
        assert!(result
            .effect_domains
            .iter()
            .any(|domain| domain.domain == "nix_store"));
        let calls = runner.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "nix");
        assert!(calls[0].1.contains(&"eval".to_string()));
        assert!(calls[0].1.contains(&"--json".to_string()));
        assert!(calls[0].1.contains(&"pure-eval".to_string()));
        assert!(calls[0].1.iter().any(|arg| arg.ends_with("#packages")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn nixd_probe_does_not_panic() {
        let mut service = NixdService::new(".");
        let status = service.probe();
        assert!(matches!(
            status.status.state,
            nve_model::FactState::Ready
                | nve_model::FactState::Unavailable
                | nve_model::FactState::Error
        ));
        service.shutdown();
    }

    #[test]
    fn catalog_json_is_valid() {
        let raw = include_str!("../../../catalogs/part1.json");
        let value: serde_json::Value = serde_json::from_str(raw).unwrap();
        assert!(value["source"]
            .as_str()
            .unwrap()
            .contains("cdaea047fcab9e534ffff5011e32872ec500665d"));
        assert!(value["source"].as_str().unwrap().contains("Nix 2.35"));
        let _ = HashMap::<String, String>::new();
        let _ = Span::default();
    }
}
