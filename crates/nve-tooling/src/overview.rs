use crate::flake::{attr_names, literal_path, literal_string, node_span, parse_flake_inputs};
use crate::list_files;
use crate::lock::lock_graph;
use crate::util::{basename, normalize_join, normalize_rel_path, parent_rel, sha256_hex};
use nve_model::{
    Contributor, FactMeta, FactState, FileOverview, OverviewEdge, OverviewNode, ProvenanceSource,
    Span,
};
use rnix::ast::{self};
use rowan::ast::AstNode as _;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub fn file_overview(root: &Path) -> Result<FileOverview, String> {
    let files = list_files(root)?;
    let root_file = if files.iter().any(|file| file == "flake.nix") {
        "flake.nix".to_string()
    } else {
        files.first().cloned().unwrap_or_default()
    };

    let mut diagnostics = Vec::new();
    let mut nodes: BTreeMap<String, OverviewNode> = BTreeMap::new();
    let mut edges: BTreeMap<String, OverviewEdge> = BTreeMap::new();
    let mut file_hashes: BTreeMap<String, String> = BTreeMap::new();
    let mut flake_source: Option<String> = None;

    for file in &files {
        let path = root.join(file);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                diagnostics.push(format!("read {file}: {err}"));
                continue;
            }
        };
        let hash = sha256_hex(&bytes);
        file_hashes.insert(file.clone(), hash.clone());
        let kind = if file == "flake.nix" {
            "flake"
        } else if file == "flake.lock" {
            "lock_file"
        } else {
            "file"
        };
        let source_kind = if kind == "lock_file" {
            ProvenanceSource::LockFile
        } else {
            ProvenanceSource::StaticAnalysis
        };
        let meta = FactMeta {
            source: source_kind,
            state: FactState::Ready,
            version_key: Some(hash.clone()),
            detail: Some(format!("{kind} {file}")),
            contributors: vec![Contributor {
                file: Some(file.clone()),
                span: Span::new(0, bytes.len()),
                role: Some(kind.to_string()),
            }],
            ..FactMeta::default()
        };
        nodes.insert(
            file.clone(),
            OverviewNode {
                id: file.clone(),
                label: basename(file),
                kind: kind.to_string(),
                path: Some(file.clone()),
                tags: Vec::new(),
                meta,
            },
        );

        if file.ends_with(".nix") {
            let source = String::from_utf8_lossy(&bytes).to_string();
            if file == "flake.nix" {
                flake_source = Some(source.clone());
            }
            collect_nix_edges(root, file, &source, &hash, &mut edges, &mut diagnostics);
        }
    }

    // Lock graph nodes and lock resolution edges.
    let lock = lock_graph(root)?;
    if root.join("flake.lock").exists() {
        for diagnostic in &lock.diagnostics {
            diagnostics.push(format!("lock: {diagnostic}"));
        }
    }
    for lock_node in &lock.nodes {
        let freshness = lock_node.freshness.as_deref().unwrap_or("unknown");
        let span = lock_node.source_span.unwrap_or_default();
        nodes.insert(
            lock_node.id.clone(),
            OverviewNode {
                id: lock_node.id.clone(),
                label: lock_node.label.clone(),
                kind: "lock_node".to_string(),
                path: Some("flake.lock".to_string()),
                tags: vec![format!("freshness:{freshness}")],
                meta: FactMeta {
                    source: ProvenanceSource::LockFile,
                    state: FactState::Ready,
                    version_key: lock.meta.version_key.clone(),
                    detail: Some(format!("freshness: {freshness}")),
                    contributors: vec![Contributor {
                        file: Some("flake.lock".to_string()),
                        span,
                        role: Some("lock_node".to_string()),
                    }],
                    ..FactMeta::default()
                },
            },
        );
        let edge_id = format!("lock_resolution:{}", lock_node.label);
        edges
            .entry(edge_id.clone())
            .or_insert_with(|| OverviewEdge {
                id: edge_id,
                source: "flake.lock".to_string(),
                target: lock_node.id.clone(),
                kind: "lock_resolution".to_string(),
                label: Some(lock_node.label.clone()),
                unresolved: false,
                meta: FactMeta {
                    source: ProvenanceSource::LockFile,
                    state: FactState::Ready,
                    version_key: lock.meta.version_key.clone(),
                    detail: Some(format!("resolves {}", lock_node.label)),
                    contributors: vec![Contributor {
                        file: Some("flake.lock".to_string()),
                        span,
                        role: Some("lock_resolution".to_string()),
                    }],
                    ..FactMeta::default()
                },
            });
    }

    // Flake input declarations from root flake.nix.
    if let Some(source) = flake_source.as_deref() {
        let flake_hash = file_hashes.get("flake.nix").cloned();
        for decl in parse_flake_inputs(source) {
            let lock_exists = lock
                .nodes
                .iter()
                .any(|node| node.label == decl.name || node.id == format!("lock:{}", decl.name));
            let target = if lock_exists {
                format!("lock:{}", decl.name)
            } else {
                let external_id = format!("input:{}", decl.name);
                nodes
                    .entry(external_id.clone())
                    .or_insert_with(|| OverviewNode {
                        id: external_id.clone(),
                        label: decl.name.clone(),
                        kind: "external_input".to_string(),
                        path: None,
                        tags: vec!["unresolved".to_string()],
                        meta: FactMeta {
                            source: ProvenanceSource::StaticAnalysis,
                            state: FactState::Partial,
                            version_key: flake_hash.clone(),
                            detail: Some("flake input has no lock entry".to_string()),
                            contributors: vec![Contributor {
                                file: Some("flake.nix".to_string()),
                                span: decl.span,
                                role: Some("external_input".to_string()),
                            }],
                            ..FactMeta::default()
                        },
                    });
                external_id
            };
            let edge_id = format!("flake_input:{}", decl.name);
            edges
                .entry(edge_id.clone())
                .or_insert_with(|| OverviewEdge {
                    id: edge_id,
                    source: "flake.nix".to_string(),
                    target,
                    kind: "flake_input".to_string(),
                    label: Some(decl.name.clone()),
                    unresolved: !lock_exists,
                    meta: FactMeta {
                        source: ProvenanceSource::StaticAnalysis,
                        state: FactState::Ready,
                        version_key: flake_hash.clone(),
                        detail: Some(format!("flake input {}", decl.name)),
                        contributors: vec![Contributor {
                            file: Some("flake.nix".to_string()),
                            span: decl.span,
                            role: Some("flake_input".to_string()),
                        }],
                        ..FactMeta::default()
                    },
                });
        }
    }

    let mut hash_input = String::new();
    for (file, hash) in &file_hashes {
        hash_input.push_str(file);
        hash_input.push(':');
        hash_input.push_str(hash);
        hash_input.push('\n');
    }
    let version_key = sha256_hex(hash_input.as_bytes());
    let meta = FactMeta {
        source: ProvenanceSource::StaticAnalysis,
        state: if diagnostics.is_empty() {
            FactState::Ready
        } else {
            FactState::Partial
        },
        version_key: Some(version_key),
        detail: Some(format!(
            "{} files, {} nodes, {} edges",
            files.len(),
            nodes.len(),
            edges.len()
        )),
        contributors: Vec::new(),
        refresh: None,
    };

    Ok(FileOverview {
        root: root_file,
        nodes: nodes.into_values().collect(),
        edges: edges.into_values().collect(),
        diagnostics,
        meta,
    })
}

fn collect_nix_edges(
    root: &Path,
    source_file: &str,
    source: &str,
    source_hash: &str,
    edges: &mut BTreeMap<String, OverviewEdge>,
    diagnostics: &mut Vec<String>,
) {
    let parsed = rnix::Root::parse(source);
    for error in parsed.errors() {
        diagnostics.push(format!("{source_file}: parse error: {error}"));
    }
    let syntax = parsed.syntax();
    let mut import_arg_starts: HashSet<usize> = HashSet::new();

    for node in syntax.descendants() {
        let Some(apply) = ast::Apply::cast(node.clone()) else {
            continue;
        };
        let Some(ast::Expr::Ident(ident)) = apply.lambda() else {
            continue;
        };
        if ident.to_string() != "import" {
            continue;
        }
        let Some(argument) = apply.argument() else {
            continue;
        };
        let raw = match &argument {
            ast::Expr::Path(path) => literal_path(path),
            ast::Expr::Str(string) => literal_string(string),
            _ => None,
        };
        let Some(raw) = raw else {
            continue;
        };
        if raw.starts_with('<') || raw.trim().is_empty() {
            continue;
        }
        import_arg_starts.insert(u32::from(argument.syntax().text_range().start()) as usize);
        let Some(target) = resolve_repo_path(root, source_file, &raw, false) else {
            continue;
        };
        let start = u32::from(apply.syntax().text_range().start()) as usize;
        let span = node_span(apply.syntax());
        let id = format!("import:{source_file}:{start}");
        let unresolved = !root.join(&target).is_file();
        edges.entry(id.clone()).or_insert_with(|| OverviewEdge {
            id,
            source: source_file.to_string(),
            target,
            kind: "import".to_string(),
            label: Some(raw.clone()),
            unresolved,
            meta: FactMeta {
                source: ProvenanceSource::StaticAnalysis,
                state: FactState::Ready,
                version_key: Some(source_hash.to_string()),
                detail: Some(format!("import {raw}")),
                contributors: vec![Contributor {
                    file: Some(source_file.to_string()),
                    span,
                    role: Some("import".to_string()),
                }],
                ..FactMeta::default()
            },
        });
    }

    for node in syntax.descendants() {
        let start = u32::from(node.text_range().start()) as usize;
        if import_arg_starts.contains(&start) {
            continue;
        }
        if let Some(path) = ast::Path::cast(node.clone()) {
            let Some(raw) = literal_path(&path) else {
                continue;
            };
            if raw.starts_with('<') || raw.trim().is_empty() {
                continue;
            }
            let Some(target) = resolve_repo_path(root, source_file, &raw, false) else {
                continue;
            };
            if target.is_empty() || target == "." {
                continue;
            }
            let kind = if is_in_modules_list(&node) {
                "module_inclusion"
            } else {
                "path_reference"
            };
            add_path_edge(
                root,
                source_file,
                source_hash,
                start,
                &node,
                &target,
                kind,
                !root.join(&target).exists(),
                edges,
            );
        } else if let Some(string) = ast::Str::cast(node.clone()) {
            if string
                .syntax()
                .parent()
                .map(|parent| parent.kind() == rnix::SyntaxKind::NODE_ATTRPATH)
                .unwrap_or(false)
            {
                continue;
            }
            let Some(raw) = literal_string(&string) else {
                continue;
            };
            if !looks_like_repo_path(&raw) {
                continue;
            }
            let Some(target) = resolve_repo_path(root, source_file, &raw, true) else {
                continue;
            };
            if target.is_empty() || target == "." {
                continue;
            }
            let unresolved = !root.join(&target).is_file();
            let explicit_path = raw.starts_with("./")
                || raw.starts_with("../")
                || raw.starts_with('/')
                || raw.ends_with(".nix");
            if unresolved && !explicit_path {
                continue;
            }
            let kind = if is_in_modules_list(&node) {
                "module_inclusion"
            } else {
                "path_reference"
            };
            add_path_edge(
                root,
                source_file,
                source_hash,
                start,
                &node,
                &target,
                kind,
                unresolved,
                edges,
            );
        }
    }
}

fn add_path_edge(
    _root: &Path,
    source_file: &str,
    source_hash: &str,
    start: usize,
    node: &rnix::SyntaxNode,
    target: &str,
    kind: &str,
    unresolved: bool,
    edges: &mut BTreeMap<String, OverviewEdge>,
) {
    let id = format!("path:{source_file}:{start}:{target}");
    let span = node_span(node);
    edges.entry(id.clone()).or_insert_with(|| OverviewEdge {
        id,
        source: source_file.to_string(),
        target: target.to_string(),
        kind: kind.to_string(),
        label: Some(target.to_string()),
        unresolved,
        meta: FactMeta {
            source: ProvenanceSource::StaticAnalysis,
            state: FactState::Ready,
            version_key: Some(source_hash.to_string()),
            detail: Some(format!("{kind} {target}")),
            contributors: vec![Contributor {
                file: Some(source_file.to_string()),
                span,
                role: Some(kind.to_string()),
            }],
            ..FactMeta::default()
        },
    });
}

fn resolve_repo_path(
    root: &Path,
    source_file: &str,
    raw: &str,
    prefer_root: bool,
) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with('<') || raw.contains("${") {
        return None;
    }
    if raw.starts_with('/') {
        if let Ok(relative) = Path::new(raw).strip_prefix(root) {
            return Some(normalize_rel_path(&relative.to_string_lossy()));
        }
        let trimmed = raw.trim_start_matches('/');
        if root.join(trimmed).exists() {
            return Some(normalize_rel_path(trimmed));
        }
        return Some(normalize_rel_path(trimmed));
    }
    let source_dir = parent_rel(source_file);
    let relative_to_source = normalize_join(&source_dir, raw);
    let relative_to_root = normalize_join("", raw);
    let candidates = if raw.starts_with("./") || raw.starts_with("../") {
        vec![relative_to_source]
    } else if prefer_root {
        vec![relative_to_root, relative_to_source]
    } else {
        vec![relative_to_source, relative_to_root]
    };
    for candidate in &candidates {
        if root.join(candidate).exists() {
            return Some(normalize_target(candidate));
        }
    }
    candidates
        .into_iter()
        .next()
        .map(|candidate| normalize_target(&candidate))
}

fn normalize_target(target: &str) -> String {
    if target.is_empty() {
        ".".to_string()
    } else {
        target.to_string()
    }
}

fn looks_like_repo_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return false;
    }
    if trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    if trimmed.contains(':') || trimmed.contains('?') || trimmed.contains('#') {
        return false;
    }
    if trimmed.starts_with("sha256-")
        || trimmed.starts_with("sha512-")
        || trimmed.starts_with("sha1-")
        || trimmed.starts_with("//")
    {
        return false;
    }
    if trimmed == "." || trimmed == ".." {
        return false;
    }
    trimmed.contains('/') || trimmed.ends_with(".nix")
}

fn is_in_modules_list(node: &rnix::SyntaxNode) -> bool {
    for ancestor in node.ancestors() {
        let Some(list) = ast::List::cast(ancestor.clone()) else {
            continue;
        };
        let mut parent = list.syntax().parent();
        while let Some(current) = parent {
            if let Some(attrpath_value) = ast::AttrpathValue::cast(current.clone()) {
                if let Some(attrpath) = attrpath_value.attrpath() {
                    if let Some(names) = attr_names(&attrpath) {
                        if names
                            .last()
                            .map(|name| name == "modules" || name == "imports")
                            .unwrap_or(false)
                        {
                            return true;
                        }
                    }
                }
                break;
            }
            if current.kind() == rnix::SyntaxKind::NODE_PAREN {
                parent = current.parent();
            } else {
                break;
            }
        }
    }
    false
}
