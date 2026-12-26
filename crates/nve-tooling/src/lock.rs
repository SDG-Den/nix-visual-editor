use crate::flake::{parse_flake_inputs, InputDecl};
use crate::util::sha256_hex;
use nve_model::{
    Contributor, FactMeta, FactState, LockEdge, LockFreshness, LockGraph, LockNode,
    ProvenanceSource, Span,
};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

const SUPPORTED_LOCK_VERSION: u64 = 7;

pub fn lock_graph(root: &Path) -> Result<LockGraph, String> {
    let lock_path = root.join("flake.lock");
    let raw = match std::fs::read_to_string(&lock_path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let detail = "flake.lock not found".to_string();
            return Ok(LockGraph {
                version: None,
                root: None,
                nodes: Vec::new(),
                edges: Vec::new(),
                diagnostics: vec![detail.clone()],
                raw: String::new(),
                freshness: LockFreshness {
                    state: "unknown".to_string(),
                    details: vec![detail.clone()],
                    meta: FactMeta::with_source(ProvenanceSource::LockFile)
                        .state(FactState::Unavailable)
                        .detail(detail.clone()),
                },
                meta: FactMeta::with_source(ProvenanceSource::LockFile)
                    .state(FactState::Unavailable)
                    .detail(detail),
            });
        }
        Err(err) => return Err(format!("read flake.lock: {err}")),
    };

    let lock_hash = sha256_hex(raw.as_bytes());
    let mut diagnostics = Vec::new();
    let mut meta_state = FactState::Ready;

    let value: Value = match serde_json::from_str(&raw) {
        Ok(value) => value,
        Err(err) => {
            let detail = format!("invalid flake.lock JSON: {err}");
            diagnostics.push(detail.clone());
            return Ok(LockGraph {
                version: None,
                root: None,
                nodes: Vec::new(),
                edges: Vec::new(),
                diagnostics,
                raw,
                freshness: LockFreshness {
                    state: "unknown".to_string(),
                    details: vec![detail.clone()],
                    meta: FactMeta::with_source(ProvenanceSource::LockFile)
                        .state(FactState::Error)
                        .version(lock_hash.clone())
                        .detail(detail.clone()),
                },
                meta: FactMeta::with_source(ProvenanceSource::LockFile)
                    .state(FactState::Error)
                    .version(lock_hash)
                    .detail(detail),
            });
        }
    };

    let version = value.get("version").and_then(Value::as_u64);
    match version {
        None => {
            diagnostics.push("flake.lock is missing a numeric version".to_string());
            meta_state = FactState::Partial;
        }
        Some(version) if version > SUPPORTED_LOCK_VERSION => {
            diagnostics.push(format!(
                "unsupported flake.lock version {version}; supported up to {SUPPORTED_LOCK_VERSION}"
            ));
            meta_state = FactState::Partial;
        }
        Some(_) => {}
    }

    let root_name = value
        .get("root")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    if root_name.is_none() {
        diagnostics.push("flake.lock is missing a root node name".to_string());
        meta_state = FactState::Partial;
    }

    let nodes_object = value.get("nodes").and_then(Value::as_object);
    if nodes_object.is_none() {
        diagnostics.push("flake.lock is missing a nodes object".to_string());
        meta_state = FactState::Partial;
    }

    let mut nodes: Vec<LockNode> = Vec::new();
    let mut edges: Vec<LockEdge> = Vec::new();
    let mut edge_ids: HashSet<String> = HashSet::new();
    let mut node_spans: BTreeMap<String, Span> = BTreeMap::new();

    if let Some(nodes_map) = nodes_object {
        for (key, node_value) in nodes_map {
            let source_span = find_key_span(&raw, key);
            node_spans.insert(key.clone(), source_span);
            let original = node_value.get("original").cloned();
            let locked = node_value.get("locked").cloned();
            let mut inputs = Vec::new();
            if let Some(inputs_map) = node_value.get("inputs").and_then(Value::as_object) {
                for (input_name, input_value) in inputs_map {
                    let target = input_target_name(input_name, input_value);
                    if !inputs.contains(&target) {
                        inputs.push(target);
                    }
                }
            }
            inputs.sort();
            let meta = FactMeta::with_source(ProvenanceSource::LockFile)
                .state(FactState::Ready)
                .version(lock_hash.clone())
                .detail(format!("lock node {key}"));
            nodes.push(LockNode {
                id: format!("lock:{key}"),
                label: key.clone(),
                kind: "lock_node".to_string(),
                original,
                locked,
                inputs,
                freshness: None,
                evidence: Vec::new(),
                source_span: Some(source_span),
                meta: FactMeta {
                    contributors: vec![Contributor {
                        file: Some("flake.lock".to_string()),
                        span: source_span,
                        role: Some("lock_node".to_string()),
                    }],
                    ..meta
                },
            });

            if let Some(inputs_map) = node_value.get("inputs").and_then(Value::as_object) {
                for (input_name, input_value) in inputs_map {
                    let target = input_target_name(input_name, input_value);
                    let follows = input_is_follows(input_value);
                    let id = format!("lock:{key}:{input_name}");
                    if !edge_ids.insert(id.clone()) {
                        continue;
                    }
                    let label = if follows {
                        Some(format!("follows {target}"))
                    } else {
                        Some(target.clone())
                    };
                    edges.push(LockEdge {
                        id,
                        source: format!("lock:{key}"),
                        target: format!("lock:{target}"),
                        kind: "lock_input".to_string(),
                        label,
                        follows,
                        meta: FactMeta {
                            source: ProvenanceSource::LockFile,
                            state: FactState::Ready,
                            version_key: Some(lock_hash.clone()),
                            detail: Some(format!("input {input_name}")),
                            contributors: vec![Contributor {
                                file: Some("flake.lock".to_string()),
                                span: source_span,
                                role: Some("lock_input".to_string()),
                            }],
                            ..FactMeta::default()
                        },
                    });
                }
            }
        }
    }

    // Derive source input declarations from flake.nix when present.
    let flake_path = root.join("flake.nix");
    let source_decls: Vec<InputDecl> = match std::fs::read_to_string(&flake_path) {
        Ok(source) => parse_flake_inputs(&source),
        Err(_) => Vec::new(),
    };
    let flake_present = flake_path.is_file();

    let root_key = root_name.clone().unwrap_or_else(|| "root".to_string());
    let direct_root_inputs: HashSet<String> = nodes_object
        .and_then(|map| map.get(&root_key))
        .and_then(|node| node.get("inputs"))
        .and_then(Value::as_object)
        .map(|inputs| inputs.keys().cloned().collect())
        .unwrap_or_default();

    let mut source_by_name: BTreeMap<String, &InputDecl> = BTreeMap::new();
    for decl in &source_decls {
        source_by_name.insert(decl.name.clone(), decl);
    }

    let mut mismatch = false;
    let mut missing_evidence = false;
    let mut details: Vec<String> = Vec::new();

    for node in &mut nodes {
        let name = node.label.clone();
        if name == root_key {
            node.freshness = Some("current".to_string());
            node.evidence = vec!["lock root".to_string()];
            details.push(format!("{name}: lock root"));
            continue;
        }
        if !flake_present {
            missing_evidence = true;
            let evidence =
                vec!["flake.nix not available; source declaration evidence missing".to_string()];
            details.push(format!("{name}: {}", evidence[0]));
            node.freshness = Some("unknown".to_string());
            node.evidence = evidence;
            continue;
        }
        if let Some(decl) = source_by_name.get(&name) {
            let (freshness, evidence) = compare_source_decl(decl, node);
            if freshness == "source_changed" {
                mismatch = true;
            } else if freshness == "incomplete" || freshness == "unknown" {
                missing_evidence = true;
            }
            for line in &evidence {
                details.push(format!("{name}: {line}"));
            }
            node.freshness = Some(freshness.to_string());
            node.evidence = evidence;
        } else if direct_root_inputs.contains(&name) {
            mismatch = true;
            let evidence = vec!["lock input has no declaration in flake.nix".to_string()];
            details.push(format!("{name}: {}", evidence[0]));
            node.freshness = Some("source_changed".to_string());
            node.evidence = evidence;
        } else {
            missing_evidence = true;
            let evidence =
                vec!["transitive lock node; no top-level source declaration".to_string()];
            details.push(format!("{name}: {}", evidence[0]));
            node.freshness = Some("unknown".to_string());
            node.evidence = evidence;
        }
    }

    if flake_present {
        for decl in &source_decls {
            if !nodes.iter().any(|node| node.label == decl.name) {
                mismatch = true;
                details.push(format!(
                    "{}: source input declared in flake.nix is missing from flake.lock",
                    decl.name
                ));
            }
        }
    } else {
        missing_evidence = true;
        details.push("flake.nix not found; source input declarations unavailable".to_string());
    }

    let freshness_state = if mismatch {
        "source_changed"
    } else if missing_evidence {
        "incomplete"
    } else {
        "current"
    };

    let freshness = LockFreshness {
        state: freshness_state.to_string(),
        details,
        meta: FactMeta::with_source(ProvenanceSource::LockFile)
            .state(FactState::Ready)
            .version(lock_hash.clone())
            .detail(freshness_state),
    };

    let meta = FactMeta::with_source(ProvenanceSource::LockFile)
        .state(meta_state)
        .version(lock_hash)
        .detail(if diagnostics.is_empty() {
            format!("flake.lock parsed; freshness {freshness_state}")
        } else {
            diagnostics.join("; ")
        });

    Ok(LockGraph {
        version,
        root: root_name,
        nodes,
        edges,
        diagnostics,
        raw,
        freshness,
        meta,
    })
}

fn compare_source_decl(decl: &InputDecl, node: &LockNode) -> (String, Vec<String>) {
    let mut evidence = Vec::new();
    let mut mismatch = false;
    let mut compared = false;
    let mut incomplete = false;

    if decl.fields.is_empty() {
        return (
            "incomplete".to_string(),
            vec!["source declaration has no literal fields".to_string()],
        );
    }

    let Some(original) = node.original.as_ref().and_then(Value::as_object) else {
        return (
            "incomplete".to_string(),
            vec!["lock node has no original spec".to_string()],
        );
    };
    let locked = node.locked.as_ref().and_then(Value::as_object);

    let has_explicit_type = decl.field("type").is_some();
    if let Some(source_url) = decl.field("url") {
        if has_explicit_type {
            if let Some(original_url) = json_str(original, "url") {
                compared = true;
                if normalize_field_url(source_url) == normalize_field_url(original_url) {
                    evidence.push(format!("url matches original ({original_url})"));
                } else {
                    mismatch = true;
                    evidence.push(format!(
                        "url '{source_url}' does not match original '{original_url}'"
                    ));
                }
            } else if let Some(canonical) = canonical_from_original(original) {
                compared = true;
                if normalize_flake_ref(source_url) == normalize_flake_ref(&canonical) {
                    evidence.push(format!("url matches original ({canonical})"));
                } else {
                    mismatch = true;
                    evidence.push(format!(
                        "url '{source_url}' does not match original '{canonical}'"
                    ));
                }
            } else {
                incomplete = true;
                evidence.push("original spec has no canonical url".to_string());
            }
        } else if let Some(canonical) = canonical_from_original(original) {
            compared = true;
            if normalize_flake_ref(source_url) == normalize_flake_ref(&canonical) {
                evidence.push(format!("url matches original ({canonical})"));
            } else {
                mismatch = true;
                evidence.push(format!(
                    "url '{source_url}' does not match original '{canonical}'"
                ));
            }
        } else if let Some(original_url) = json_str(original, "url") {
            compared = true;
            if normalize_field_url(source_url) == normalize_field_url(original_url) {
                evidence.push(format!("url matches original ({original_url})"));
            } else {
                mismatch = true;
                evidence.push(format!(
                    "url '{source_url}' does not match original '{original_url}'"
                ));
            }
        } else {
            incomplete = true;
            evidence.push("original spec has no canonical url".to_string());
        }
    }

    for field in ["type", "owner", "repo", "ref", "path", "id", "dir"] {
        let Some(source_value) = decl.field(field) else {
            continue;
        };
        compared = true;
        match json_str(original, field) {
            Some(original_value) if original_value == source_value => {
                evidence.push(format!("{field} matches original ({source_value})"));
            }
            Some(original_value) => {
                mismatch = true;
                evidence.push(format!(
                    "{field} '{source_value}' does not match original '{original_value}'"
                ));
            }
            None => {
                mismatch = true;
                evidence.push(format!(
                    "{field} '{source_value}' is not present in original spec"
                ));
            }
        }
    }

    if let Some(source_rev) = decl.field("rev") {
        compared = true;
        let lock_rev =
            json_str(original, "rev").or_else(|| locked.and_then(|locked| json_str(locked, "rev")));
        match lock_rev {
            Some(lock_rev) if lock_rev == source_rev => {
                evidence.push(format!("rev matches lock ({source_rev})"));
            }
            Some(lock_rev) => {
                mismatch = true;
                evidence.push(format!(
                    "rev '{source_rev}' does not match lock '{lock_rev}'"
                ));
            }
            None => {
                mismatch = true;
                evidence.push(format!("rev '{source_rev}' is not present in lock"));
            }
        }
    }

    if let Some(source_nar_hash) = decl.field("narHash") {
        compared = true;
        let lock_hash = locked
            .and_then(|locked| json_str(locked, "narHash"))
            .or_else(|| json_str(original, "narHash"));
        match lock_hash {
            Some(lock_hash) if lock_hash == source_nar_hash => {
                evidence.push(format!("narHash matches lock ({source_nar_hash})"));
            }
            Some(lock_hash) => {
                mismatch = true;
                evidence.push(format!(
                    "narHash '{source_nar_hash}' does not match lock '{lock_hash}'"
                ));
            }
            None => {
                mismatch = true;
                evidence.push(format!(
                    "narHash '{source_nar_hash}' is not present in lock"
                ));
            }
        }
    }

    if let Some(source_flake) = decl.field("flake") {
        compared = true;
        let original_flake = json_str(original, "flake").unwrap_or("true");
        if original_flake == source_flake {
            evidence.push(format!("flake matches original ({source_flake})"));
        } else {
            mismatch = true;
            evidence.push(format!(
                "flake '{source_flake}' does not match original '{original_flake}'"
            ));
        }
    }

    if let Some(source_follows) = decl.field("follows") {
        compared = true;
        match json_str(original, "follows") {
            Some(original_follows) if original_follows == source_follows => {
                evidence.push(format!("follows matches original ({source_follows})"));
            }
            Some(original_follows) => {
                mismatch = true;
                evidence.push(format!(
                    "follows '{source_follows}' does not match original '{original_follows}'"
                ));
            }
            None => {
                mismatch = true;
                evidence.push(format!(
                    "follows '{source_follows}' is not present in original spec"
                ));
            }
        }
    }

    if !compared && !mismatch {
        incomplete = true;
        evidence.push("no comparable literal fields in source declaration".to_string());
    }

    let freshness = if mismatch {
        "source_changed"
    } else if incomplete {
        "incomplete"
    } else {
        "current"
    };
    (freshness.to_string(), evidence)
}

fn canonical_from_original(original: &Map<String, Value>) -> Option<String> {
    let kind = json_str(original, "type")?;
    let mut canonical = match kind {
        "github" => {
            let owner = json_str(original, "owner")?;
            let repo = json_str(original, "repo")?;
            let mut value = format!("github:{owner}/{repo}");
            if let Some(reference) = json_str(original, "ref") {
                value.push('/');
                value.push_str(reference);
            } else if let Some(rev) = json_str(original, "rev") {
                value.push('/');
                value.push_str(rev);
            }
            value
        }
        "git" => {
            let url = json_str(original, "url")?;
            let mut value = if url.starts_with("git+") {
                url.to_string()
            } else {
                format!("git+{url}")
            };
            if let Some(reference) = json_str(original, "ref") {
                push_query(&mut value, "ref", reference);
            } else if let Some(rev) = json_str(original, "rev") {
                push_query(&mut value, "rev", rev);
            }
            value
        }
        "path" => {
            let path = json_str(original, "path")?;
            if path.starts_with("path:") {
                path.to_string()
            } else {
                format!("path:{path}")
            }
        }
        "tarball" => {
            let url = json_str(original, "url")?;
            if url.starts_with("http://") || url.starts_with("https://") {
                url.to_string()
            } else if url.starts_with("tarball+") || url.starts_with("tarball:") {
                url.to_string()
            } else {
                format!("tarball:{url}")
            }
        }
        "indirect" => {
            let id = json_str(original, "id")?;
            let mut value = format!("indirect:{id}");
            if let Some(reference) = json_str(original, "ref") {
                value.push('/');
                value.push_str(reference);
            }
            value
        }
        "mercurial" | "hg" => {
            let url = json_str(original, "url")?;
            if url.starts_with("hg+") {
                url.to_string()
            } else {
                format!("hg+{url}")
            }
        }
        "file" => {
            let url = json_str(original, "url")?;
            if url.starts_with("file+") {
                url.to_string()
            } else {
                format!("file+{url}")
            }
        }
        _ => {
            if let Some(url) = json_str(original, "url") {
                url.to_string()
            } else {
                return None;
            }
        }
    };
    if let Some(dir) = json_str(original, "dir") {
        push_query(&mut canonical, "dir", dir);
    }
    Some(canonical)
}

fn push_query(value: &mut String, key: &str, val: &str) {
    if value.contains('?') {
        value.push('&');
    } else {
        value.push('?');
    }
    value.push_str(key);
    value.push('=');
    value.push_str(val);
}

fn normalize_flake_ref(value: &str) -> String {
    let trimmed = value.trim();
    if let Some(rest) = trimmed.strip_prefix("tarball+") {
        format!("tarball:{rest}")
    } else {
        trimmed.to_string()
    }
}

fn normalize_field_url(value: &str) -> String {
    let trimmed = value.trim();
    for prefix in ["git+", "tarball+", "hg+", "file+"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    trimmed.to_string()
}

fn input_target_name(input_name: &str, value: &Value) -> String {
    match value {
        Value::String(target) => target.clone(),
        Value::Array(parts) => parts
            .iter()
            .rev()
            .find_map(Value::as_str)
            .map(ToString::to_string)
            .unwrap_or_else(|| input_name.to_string()),
        Value::Object(map) => {
            if let Some(follows) = map.get("follows").and_then(Value::as_str) {
                follows
                    .split('/')
                    .filter(|part| !part.is_empty())
                    .last()
                    .unwrap_or(follows)
                    .to_string()
            } else if let Some(path) = map.get("path").and_then(Value::as_array) {
                path.iter()
                    .rev()
                    .find_map(Value::as_str)
                    .map(ToString::to_string)
                    .unwrap_or_else(|| input_name.to_string())
            } else {
                input_name.to_string()
            }
        }
        _ => input_name.to_string(),
    }
}

fn input_is_follows(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.contains_key("follows") || map.contains_key("path"),
        Value::Array(parts) => parts.len() > 1,
        _ => false,
    }
}

fn json_str<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

fn find_key_span(raw: &str, key: &str) -> Span {
    let needle = format!("\"{key}\"");
    match raw.find(&needle) {
        Some(start) => Span::new(start, start + needle.len()),
        None => Span::default(),
    }
}
