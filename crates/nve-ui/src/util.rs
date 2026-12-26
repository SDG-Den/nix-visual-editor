use nve_model::{
    BindingInfo, Choice, DocumentModel, FieldDescriptor, FileOverview, ModelNode, OverviewEdge,
    OverviewNode, Span, CLASS_EXPRESSION, CLASS_FIELD_ROW, KIND_LITERAL_ATTRSET,
    KIND_VIRTUAL_CONTAINER,
};
use nve_tooling::SchemaRuntime;
use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};

pub const OVERVIEW_EDGE_KINDS: [&str; 5] = [
    "import",
    "path_reference",
    "module_inclusion",
    "flake_input",
    "lock_resolution",
];

pub fn clamp_char_boundary(source: &str, mut index: usize) -> usize {
    index = index.min(source.len());
    while index > 0 && !source.is_char_boundary(index) {
        index -= 1;
    }
    index
}

pub fn slice_span(source: &str, span: Span) -> String {
    let start = clamp_char_boundary(source, span.start);
    let mut end = span.end.min(source.len());
    while end < source.len() && !source.is_char_boundary(end) {
        end += 1;
    }
    if end < start {
        return String::new();
    }
    source[start..end].to_string()
}

/// Returns `(line, column)` where `line` is 1-based and `column` is the byte
/// offset from the start of that line.
pub fn line_col(source: &str, offset: usize) -> (u32, u32) {
    let offset = clamp_char_boundary(source, offset);
    let before = &source[..offset];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1;
    let line_start = before.rfind('\n').map(|index| index + 1).unwrap_or(0);
    let col = offset.saturating_sub(line_start) as u32;
    (line, col)
}

/// Converts a byte offset in `source` into a character offset suitable for
/// `gtk::TextBuffer` iterators.
pub fn byte_to_char_offset(source: &str, offset: usize) -> i32 {
    let offset = clamp_char_boundary(source, offset);
    source[..offset].chars().count() as i32
}

fn normalized_components(path: &Path) -> Vec<String> {
    let mut components = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => components.push(part.to_string_lossy().to_string()),
            Component::ParentDir => {
                if components.last().map(|last| last == "..").unwrap_or(true) {
                    components.push("..".to_string());
                } else {
                    components.pop();
                }
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    components
}

fn relative_components(from_dir: &[String], target: &[String]) -> String {
    let mut common = 0;
    while common < from_dir.len() && common < target.len() && from_dir[common] == target[common] {
        common += 1;
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in common..from_dir.len() {
        parts.push("..".to_string());
    }
    for part in &target[common..] {
        parts.push(part.clone());
    }
    if parts.is_empty() {
        return ".".to_string();
    }
    let joined = parts.join("/");
    if parts[0] == ".." {
        joined
    } else {
        format!("./{joined}")
    }
}

/// Relative path from the directory containing `from_file` to `target_file`.
/// Both paths are interpreted as repo-relative paths. The result is prefixed
/// with `./` when it does not escape the current directory and with `../`
/// segments when it does.
pub fn relative_path(from_file: &str, target_file: &str) -> String {
    let from = normalized_components(Path::new(from_file));
    let target = normalized_components(Path::new(target_file));
    let from_dir = if from.is_empty() {
        Vec::new()
    } else {
        from[..from.len() - 1].to_vec()
    };
    relative_components(&from_dir, &target)
}

/// Relative path from an absolute source file path to an absolute target path.
pub fn relative_between_paths(from_abs_file: &Path, target_abs: &Path) -> String {
    let from = normalized_components(from_abs_file);
    let target = normalized_components(target_abs);
    let from_dir = if from.is_empty() {
        Vec::new()
    } else {
        from[..from.len() - 1].to_vec()
    };
    relative_components(&from_dir, &target)
}

pub fn escape_nix_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let chars: Vec<char> = value.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '$' if index + 1 < chars.len() && chars[index + 1] == '{' => {
                out.push_str("\\${");
                index += 1;
            }
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
        index += 1;
    }
    out
}

pub fn strip_quotes(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.starts_with("''") && trimmed.ends_with("''") && trimmed.len() >= 4 {
        return Some(trimmed[2..trimmed.len() - 2].to_string());
    }
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        return Some(trimmed[1..trimmed.len() - 1].to_string());
    }
    None
}

pub fn looks_like_path(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.starts_with("./") || trimmed.starts_with("../") || trimmed.starts_with('/') {
        return true;
    }
    trimmed.contains('/') && !trimmed.chars().any(char::is_whitespace)
}

fn normalized_kind(value: Option<&str>) -> String {
    value
        .unwrap_or("")
        .chars()
        .filter(|ch| *ch != '_' && *ch != '-' && *ch != ' ')
        .flat_map(|ch| ch.to_lowercase())
        .collect()
}

/// Chooses the Nix expression text used when a file is dropped onto a field.
pub fn drop_replacement(
    descriptor: &FieldDescriptor,
    current_value: &str,
    rel_path: &str,
) -> String {
    let kind = normalized_kind(descriptor.value_kind.as_deref());
    let form = normalized_kind(descriptor.source_form.as_deref());
    let trimmed = current_value.trim_start();
    let is_quoted = trimmed.starts_with('"') || trimmed.starts_with("''");
    let is_nix_path = kind == "nixpath" || form == "nixpath";
    let unquoted_path = !is_quoted && looks_like_path(trimmed);
    let is_string_like = matches!(kind.as_str(), "string" | "stringpath" | "flakeref")
        || matches!(form.as_str(), "quotedstring" | "stringpath" | "string");
    if is_nix_path || unquoted_path {
        rel_path.to_string()
    } else if is_string_like || is_quoted {
        format!("\"{}\"", escape_nix_string(rel_path))
    } else {
        rel_path.to_string()
    }
}

pub fn decode_percent(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = &value[index + 1..index + 3];
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| value.to_string())
}

/// Computes the relative path expression for a dropped file from the current
/// file directory, handling absolute paths outside the repository too.
pub fn drop_relative_path(repo_root: &Path, current_file: &str, dropped: &str) -> String {
    let raw = dropped.trim();
    let raw = raw.strip_prefix("file://").unwrap_or(raw);
    let raw = decode_percent(raw);
    let path = PathBuf::from(&raw);
    if path.is_absolute() {
        if let Ok(stripped) = path.strip_prefix(repo_root) {
            return relative_path(current_file, stripped.to_string_lossy().as_ref());
        }
        return relative_between_paths(&repo_root.join(current_file), &path);
    }
    relative_path(current_file, &raw)
}

pub fn field_value_text(model: &DocumentModel, node: &ModelNode) -> String {
    if let Some(span) = node.value_span {
        if !span.is_empty() {
            return slice_span(&model.source, span);
        }
    }
    if let Some(value) = &node.value_text {
        return value.clone();
    }
    slice_span(&model.source, node.span)
}

pub fn field_label(node: &ModelNode) -> String {
    if node.is_dynamic {
        return match &node.name {
            Some(name) if !name.is_empty() => format!("${{{name}}}"),
            _ => "dynamic".to_string(),
        };
    }
    let kind = node.kind.to_ascii_lowercase();
    if kind.contains("inherit") {
        return match &node.name {
            Some(name) if !name.is_empty() => format!("inherit {name}"),
            _ => "inherit".to_string(),
        };
    }
    if let Some(name) = node.name.as_ref().filter(|name| !name.is_empty()) {
        return name.clone();
    }
    if let Some(label) = node.label.as_ref().filter(|label| !label.is_empty()) {
        return label.clone();
    }
    if !node.attr_path.is_empty() {
        return node.attr_path.join(".");
    }
    if node.id.is_empty() {
        "(unnamed)".to_string()
    } else {
        node.id.clone()
    }
}

pub fn container_title(node: &ModelNode) -> String {
    if let Some(name) = node.name.as_ref().filter(|name| !name.is_empty()) {
        return name.clone();
    }
    if let Some(label) = node.label.as_ref().filter(|label| !label.is_empty()) {
        return label.clone();
    }
    if !node.attr_path.is_empty() {
        return node.attr_path.join(".");
    }
    if node.kind == KIND_LITERAL_ATTRSET || node.kind == KIND_VIRTUAL_CONTAINER {
        "(root)".to_string()
    } else if node.id.is_empty() {
        "(unnamed container)".to_string()
    } else {
        node.id.clone()
    }
}

pub fn comment_display(comment: &str) -> String {
    let trimmed = comment.trim_start();
    if trimmed.starts_with('#') || trimmed.starts_with("/*") {
        comment.to_string()
    } else {
        format!("# {comment}")
    }
}

/// Children of a node in declared order, supplemented with nodes whose
/// `parent` points at the node but are not listed in `children`.
pub fn children_of<'a>(model: &'a DocumentModel, node: &ModelNode) -> Vec<&'a ModelNode> {
    let mut result = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for id in &node.children {
        if let Some(child) = model.node(id) {
            if seen.insert(child.id.clone()) {
                result.push(child);
            }
        }
    }
    for child in &model.nodes {
        if child.parent.as_deref() == Some(node.id.as_str()) && seen.insert(child.id.clone()) {
            result.push(child);
        }
    }
    result
}

/// Preorder flattening of the structural tree starting at the model root.
/// Returns `(node_id, depth)` pairs. Cycles are ignored safely.
#[allow(dead_code)]
pub fn flatten_preorder(model: &DocumentModel) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    fn walk(
        model: &DocumentModel,
        node: &ModelNode,
        depth: usize,
        out: &mut Vec<(String, usize)>,
        seen: &mut HashSet<String>,
    ) {
        if !seen.insert(node.id.clone()) {
            return;
        }
        out.push((node.id.clone(), depth));
        for child in children_of(model, node) {
            walk(model, child, depth + 1, out, seen);
        }
    }
    if let Some(root) = model.root_node() {
        walk(model, root, 0, &mut out, &mut seen);
    }
    for node in &model.nodes {
        if node.parent.is_none() && !seen.contains(&node.id) {
            walk(model, node, 0, &mut out, &mut seen);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKind {
    ClosedEnum,
    Bool,
    Suggestions,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorPlan {
    pub kind: EditorKind,
    pub choices: Vec<Choice>,
    pub allow_raw: bool,
    pub current_choice_index: Option<usize>,
    pub start_in_raw: bool,
}

pub fn choice_index_for_value(choices: &[Choice], current: &str) -> Option<usize> {
    let trimmed = current.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(index) = choices
        .iter()
        .position(|choice| choice.value.trim() == trimmed)
    {
        return Some(index);
    }
    if let Some(unquoted) = strip_quotes(trimmed) {
        if let Some(index) = choices
            .iter()
            .position(|choice| choice.value.trim() == unquoted.trim())
        {
            return Some(index);
        }
    }
    choices.iter().position(|choice| {
        strip_quotes(choice.value.trim()).as_deref().map(str::trim) == Some(trimmed)
    })
}

/// Decides which editor widget shape fits a field descriptor and its choices.
pub fn plan_editor(
    descriptor: &FieldDescriptor,
    choices: &[Choice],
    current_value: &str,
) -> EditorPlan {
    let policy = normalized_kind(descriptor.selection_policy.as_deref());
    let value_kind = normalized_kind(descriptor.value_kind.as_deref());
    let allow_raw = descriptor.raw_fallback;
    let index = choice_index_for_value(choices, current_value);

    if value_kind == "bool" {
        let bool_choices = if choices.is_empty() {
            vec![Choice::new("true", "true"), Choice::new("false", "false")]
        } else {
            choices.to_vec()
        };
        let index = choice_index_for_value(&bool_choices, current_value);
        let start_in_raw = allow_raw && index.is_none();
        return EditorPlan {
            kind: EditorKind::Bool,
            current_choice_index: Some(index.unwrap_or(0)),
            choices: bool_choices,
            allow_raw,
            start_in_raw,
        };
    }

    if policy == "closedenum" && !choices.is_empty() {
        let start_in_raw = allow_raw && index.is_none() && !current_value.trim().is_empty();
        return EditorPlan {
            kind: EditorKind::ClosedEnum,
            choices: choices.to_vec(),
            allow_raw,
            current_choice_index: Some(index.unwrap_or(0)),
            start_in_raw,
        };
    }

    let raw_policy = matches!(policy.as_str(), "rawtext" | "rawexpression" | "readonly");
    if !choices.is_empty() && !raw_policy {
        return EditorPlan {
            kind: EditorKind::Suggestions,
            choices: choices.to_vec(),
            allow_raw: true,
            current_choice_index: index,
            start_in_raw: false,
        };
    }

    let _ = KIND_VIRTUAL_CONTAINER;
    EditorPlan {
        kind: EditorKind::Raw,
        choices: Vec::new(),
        allow_raw: true,
        current_choice_index: None,
        start_in_raw: true,
    }
}

pub fn effective_choices(
    schema: &SchemaRuntime,
    model: &DocumentModel,
    node: &ModelNode,
) -> Vec<Choice> {
    if !node.descriptor.choices.is_empty() {
        return node.descriptor.choices.clone();
    }
    schema.choices_for(model, node)
}

pub fn choice_display(choice: &Choice) -> String {
    let mut text = if choice.label.trim().is_empty() || choice.label == choice.value {
        choice.value.clone()
    } else {
        format!("{} ({})", choice.label, choice.value)
    };
    if choice.deprecated {
        text.push_str(" [deprecated]");
    }
    if let Some(detail) = choice.detail.as_ref().filter(|detail| !detail.is_empty()) {
        text.push_str(&format!(" - {detail}"));
    }
    text
}

pub fn group_bindings(bindings: &[BindingInfo]) -> Vec<(String, Vec<BindingInfo>)> {
    let mut groups: BTreeMap<String, Vec<BindingInfo>> = BTreeMap::new();
    for binding in bindings {
        let kind = if binding.kind.trim().is_empty() {
            "binding".to_string()
        } else {
            binding.kind.clone()
        };
        groups.entry(kind).or_default().push(binding.clone());
    }
    groups.into_iter().collect()
}

#[allow(dead_code)]
pub fn expressions_by_parent<'a>(
    model: &'a DocumentModel,
) -> Vec<(Option<String>, Vec<&'a ModelNode>)> {
    let mut groups: Vec<(Option<String>, Vec<&ModelNode>)> = Vec::new();
    for node in &model.nodes {
        if node.class != CLASS_EXPRESSION {
            continue;
        }
        if let Some((_, list)) = groups
            .iter_mut()
            .find(|(parent, _)| parent.as_deref() == node.parent.as_deref())
        {
            list.push(node);
        } else {
            groups.push((node.parent.clone(), vec![node]));
        }
    }
    groups
}

pub fn overview_node_column(kind: &str, is_root: bool) -> usize {
    let kind = kind.to_ascii_lowercase().replace('-', "_");
    if is_root
        || kind.contains("root_flake")
        || kind.contains("root")
        || kind == "flake"
        || kind == "nested_flake"
    {
        return 0;
    }
    if kind.contains("lock")
        || kind.contains("input")
        || kind.contains("external")
        || kind.contains("channel")
        || kind.contains("registry")
        || kind.contains("store")
        || kind.contains("template")
    {
        return 2;
    }
    1
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutBox {
    pub id: String,
    pub label: String,
    pub column: usize,
    pub row: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub const OVERVIEW_BOX_WIDTH: f64 = 200.0;
pub const OVERVIEW_BOX_HEIGHT: f64 = 46.0;
pub const OVERVIEW_COLUMN_GAP: f64 = 270.0;
pub const OVERVIEW_ROW_GAP: f64 = 66.0;
pub const OVERVIEW_MARGIN_X: f64 = 28.0;
pub const OVERVIEW_MARGIN_Y: f64 = 24.0;

pub fn overview_layout(nodes: &[OverviewNode], root_id: Option<&str>) -> Vec<LayoutBox> {
    let mut column_rows: [usize; 3] = [0, 0, 0];
    let mut boxes = Vec::with_capacity(nodes.len());
    for node in nodes {
        let is_root = root_id == Some(node.id.as_str());
        let column = overview_node_column(&node.kind, is_root);
        let row = column_rows[column];
        column_rows[column] += 1;
        boxes.push(LayoutBox {
            id: node.id.clone(),
            label: node.label.clone(),
            column,
            row,
            x: OVERVIEW_MARGIN_X + column as f64 * OVERVIEW_COLUMN_GAP,
            y: OVERVIEW_MARGIN_Y + row as f64 * OVERVIEW_ROW_GAP,
            width: OVERVIEW_BOX_WIDTH,
            height: OVERVIEW_BOX_HEIGHT,
        });
    }
    boxes
}

pub fn hit_test_layout(boxes: &[LayoutBox], x: f64, y: f64) -> Option<&str> {
    boxes
        .iter()
        .find(|b| x >= b.x && x <= b.x + b.width && y >= b.y && y <= b.y + b.height)
        .map(|b| b.id.as_str())
}

pub fn overview_node_rel_path(node: &OverviewNode, repo_root: &Path) -> Option<String> {
    let raw = node.path.as_ref()?.trim();
    if raw.is_empty() {
        return None;
    }
    let path = Path::new(raw);
    let rel = if path.is_absolute() {
        path.strip_prefix(repo_root).ok()?.to_path_buf()
    } else {
        PathBuf::from(raw)
    };
    let rel = rel.to_string_lossy().replace('\\', "/");
    let rel = rel.trim_start_matches("./").to_string();
    if rel.is_empty() || rel == "." {
        None
    } else {
        Some(rel)
    }
}

pub fn is_nix_source(file: &str) -> bool {
    !file.is_empty() && file.ends_with(".nix")
}

pub fn filter_nix_files(files: impl IntoIterator<Item = String>) -> Vec<String> {
    files
        .into_iter()
        .filter(|file| is_nix_source(file))
        .collect()
}

/// Old layout caches may contain per-file tab names from the previous UI.
/// Only Canvas and Raw text exist now; everything else falls back to Canvas.
pub fn normalize_editor_tab(last_tab: Option<&str>) -> &'static str {
    match last_tab {
        Some("Raw text") => "Raw text",
        _ => "Canvas",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverviewAction {
    OpenFile(String),
    OpenProject,
}

/// Maps an overview node to the top-level navigation action it represents.
pub fn overview_node_action(
    node: &OverviewNode,
    repo_root: &Path,
    files: &[String],
) -> Option<OverviewAction> {
    let kind = node.kind.to_ascii_lowercase();
    let rel = overview_node_rel_path(node, repo_root);
    if kind.contains("lock") || rel.as_deref() == Some("flake.lock") {
        return Some(OverviewAction::OpenProject);
    }
    if let Some(rel) = rel {
        if is_nix_source(&rel) && files.iter().any(|file| file == &rel) {
            return Some(OverviewAction::OpenFile(rel));
        }
    }
    if files.iter().any(|file| file == "flake.nix")
        && (kind.contains("root_flake") || kind == "flake" || node.label == "flake.nix")
    {
        return Some(OverviewAction::OpenFile("flake.nix".to_string()));
    }
    None
}

/// For a list element returns `(list_id, element_index, element_count)`.
pub fn list_element_context(
    model: &DocumentModel,
    node_id: &str,
) -> Option<(String, usize, usize)> {
    let node = model.node(node_id)?;
    let parent_id = node.parent.as_deref()?;
    let list = model.node(parent_id)?;
    if list.class != CLASS_EXPRESSION || list.kind != "list" {
        return None;
    }
    let elements = children_of(model, list);
    let index = elements.iter().position(|element| element.id == node_id)?;
    Some((list.id.clone(), index, elements.len()))
}

#[allow(dead_code)]
pub fn overview_node_target(
    node: &OverviewNode,
    repo_root: &Path,
    files: &[String],
) -> Option<String> {
    if let Some(rel) = overview_node_rel_path(node, repo_root) {
        if files.iter().any(|file| file == &rel) {
            return Some(rel);
        }
    }
    if files.iter().any(|file| file == "flake.nix") {
        let kind = node.kind.to_ascii_lowercase();
        if kind.contains("root_flake") || kind == "flake" || node.label == "flake.nix" {
            return Some("flake.nix".to_string());
        }
    }
    None
}

pub fn filter_overview(
    overview: &FileOverview,
    filters: &BTreeMap<String, bool>,
    focus: bool,
    focus_file: Option<&str>,
    repo_root: &Path,
) -> (Vec<OverviewNode>, Vec<OverviewEdge>) {
    let edges: Vec<OverviewEdge> = overview
        .edges
        .iter()
        .filter(|edge| filters.get(&edge.kind).copied().unwrap_or(true))
        .cloned()
        .collect();
    let mut nodes: Vec<OverviewNode> = overview.nodes.clone();
    if focus {
        if let Some(focus_file) = focus_file {
            let focus_ids: HashSet<String> = overview
                .nodes
                .iter()
                .filter(|node| {
                    overview_node_rel_path(node, repo_root).as_deref() == Some(focus_file)
                })
                .map(|node| node.id.clone())
                .collect();
            if !focus_ids.is_empty() {
                let mut keep: HashSet<String> = focus_ids.clone();
                for node in &overview.nodes {
                    let kind = node.kind.to_ascii_lowercase();
                    if kind.contains("root_flake")
                        || overview.root == node.id
                        || node.label == "flake.nix"
                    {
                        keep.insert(node.id.clone());
                    }
                }
                for edge in &edges {
                    if focus_ids.contains(&edge.source) || focus_ids.contains(&edge.target) {
                        keep.insert(edge.source.clone());
                        keep.insert(edge.target.clone());
                    }
                }
                nodes.retain(|node| keep.contains(&node.id));
            }
        }
    }
    let node_ids: HashSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
    let edges = edges
        .into_iter()
        .filter(|edge| {
            node_ids.contains(edge.source.as_str()) && node_ids.contains(edge.target.as_str())
        })
        .collect();
    (nodes, edges)
}

pub struct SemanticFields<'a> {
    pub outputs: Vec<&'a ModelNode>,
    pub options: Vec<&'a ModelNode>,
}

/// Field rows under `outputs` (flake output paths) and `options` (module
/// option paths) for the current model.
pub fn semantic_fields(model: &DocumentModel) -> SemanticFields<'_> {
    let mut outputs = Vec::new();
    let mut options = Vec::new();
    for node in &model.nodes {
        if node.class != CLASS_FIELD_ROW {
            continue;
        }
        match node.attr_path.first().map(String::as_str) {
            Some("outputs") => outputs.push(node),
            Some("options") => options.push(node),
            _ => {}
        }
    }
    SemanticFields { outputs, options }
}

pub fn truncate_output(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars).collect();
    format!("{prefix}\n... (truncated, {total} chars total)")
}

pub fn short_hash(hash: &str, max_chars: usize) -> String {
    if hash.chars().count() <= max_chars {
        hash.to_string()
    } else {
        let prefix: String = hash.chars().take(max_chars).collect();
        format!("{prefix}…")
    }
}

pub fn semantic_path(node: &ModelNode) -> String {
    if node.attr_path.is_empty() {
        field_label(node)
    } else {
        node.attr_path.join(".")
    }
}

pub fn format_json_bounded(value: Option<&serde_json::Value>, max_chars: usize) -> String {
    match value {
        Some(value) => match serde_json::to_string_pretty(value) {
            Ok(text) => truncate_output(&text, max_chars),
            Err(err) => format!("<invalid json: {err}>"),
        },
        None => "(none)".to_string(),
    }
}

#[allow(dead_code)]
pub fn node_kind_badge(node: &ModelNode) -> String {
    if node.kind.trim().is_empty() {
        node.class.clone()
    } else {
        node.kind.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nve_model::{FactMeta, ScopeInfo};

    #[test]
    fn relative_path_same_dir_child_parent() {
        assert_eq!(
            relative_path("flake.nix", "nix/module.nix"),
            "./nix/module.nix"
        );
        assert_eq!(
            relative_path("nix/module.nix", "nix/dev-shell.nix"),
            "./dev-shell.nix"
        );
        assert_eq!(
            relative_path("nix/module.nix", "package.nix"),
            "../package.nix"
        );
        assert_eq!(
            relative_path("nix/module.nix", "nix/sub/child.nix"),
            "./sub/child.nix"
        );
        assert_eq!(relative_path("a/b/c.nix", "a/d/e.nix"), "../d/e.nix");
        assert_eq!(relative_path("flake.nix", "flake.nix"), "./flake.nix");
    }

    #[test]
    fn relative_between_absolute_paths() {
        let rel = relative_between_paths(
            Path::new("/repo/nix/module.nix"),
            Path::new("/repo/package.nix"),
        );
        assert_eq!(rel, "../package.nix");
        let rel = relative_between_paths(
            Path::new("/repo/flake.nix"),
            Path::new("/tmp/outside/file.nix"),
        );
        assert_eq!(rel, "../tmp/outside/file.nix");
    }

    #[test]
    fn drop_replacement_formatting_by_descriptor() {
        let path_kind = FieldDescriptor::default().value_kind("nixPath");
        assert_eq!(
            drop_replacement(&path_kind, "\"old\"", "./foo.nix"),
            "./foo.nix"
        );

        let path_form = FieldDescriptor::default().source_form("nix_path");
        assert_eq!(drop_replacement(&path_form, "", "../bar.nix"), "../bar.nix");

        let string_kind = FieldDescriptor::default().value_kind("string");
        assert_eq!(
            drop_replacement(&string_kind, "\"old\"", "./foo.nix"),
            "\"./foo.nix\""
        );

        let string_path = FieldDescriptor::default().value_kind("stringPath");
        assert_eq!(
            drop_replacement(&string_path, "\"./old\"", "../baz.nix"),
            "\"../baz.nix\""
        );

        let flake_ref = FieldDescriptor::default().value_kind("flakeRef");
        assert_eq!(
            drop_replacement(&flake_ref, "\"github:a/b\"", "./flake.nix"),
            "\"./flake.nix\""
        );

        // Unquoted path-looking current value wins and yields an unquoted path.
        let untyped = FieldDescriptor::default();
        assert_eq!(
            drop_replacement(&untyped, "./old.nix", "./new.nix"),
            "./new.nix"
        );
        // Quoted current value yields a quoted string.
        assert_eq!(
            drop_replacement(&untyped, "\"old\"", "./new.nix"),
            "\"./new.nix\""
        );
        // Otherwise falls back to an unquoted relative path.
        assert_eq!(
            drop_replacement(&untyped, "oldName", "./new.nix"),
            "./new.nix"
        );
    }

    #[test]
    fn line_col_counts_bytes_from_line_start() {
        let source = "{\n  a = 1;\n  bc = 2;\n}\n";
        let offset = source.find("bc").unwrap();
        assert_eq!(line_col(source, offset), (3, 2));
        assert_eq!(line_col(source, 0), (1, 0));
        let offset = source.find("a =").unwrap();
        assert_eq!(line_col(source, offset), (2, 2));
    }

    fn sample_model() -> DocumentModel {
        let root = ModelNode {
            id: "root".into(),
            class: "container".into(),
            kind: "literal_attrset".into(),
            children: vec!["c1".into(), "f1".into()],
            ..Default::default()
        };
        let c1 = ModelNode {
            id: "c1".into(),
            class: "container".into(),
            kind: "virtual_container".into(),
            parent: Some("root".into()),
            attr_path: vec!["meta".into()],
            children: vec!["f2".into()],
            ..Default::default()
        };
        let f1 = ModelNode {
            id: "f1".into(),
            class: "field_row".into(),
            kind: "binding".into(),
            parent: Some("root".into()),
            name: Some("description".into()),
            attr_path: vec!["description".into()],
            ..Default::default()
        };
        let f2 = ModelNode {
            id: "f2".into(),
            class: "field_row".into(),
            kind: "binding".into(),
            parent: Some("c1".into()),
            name: Some("maintainers".into()),
            attr_path: vec!["meta".into(), "maintainers".into()],
            ..Default::default()
        };
        DocumentModel {
            file: "flake.nix".into(),
            root: "root".into(),
            nodes: vec![root, c1, f1, f2],
            ..Default::default()
        }
    }

    #[test]
    fn tree_flattening_preorder_and_children() {
        let model = sample_model();
        let flat = flatten_preorder(&model);
        assert_eq!(
            flat,
            vec![
                ("root".to_string(), 0),
                ("c1".to_string(), 1),
                ("f2".to_string(), 2),
                ("f1".to_string(), 1),
            ]
        );
        let root = model.root_node().unwrap();
        let children: Vec<&str> = children_of(&model, root)
            .into_iter()
            .map(|node| node.id.as_str())
            .collect();
        assert_eq!(children, vec!["c1", "f1"]);
    }

    #[test]
    fn tree_flattening_handles_cycles_and_parent_links() {
        let mut model = sample_model();
        // Add a cycle back to root; flattening must not loop or duplicate.
        model.node_mut("c1").unwrap().children.push("root".into());
        let flat = flatten_preorder(&model);
        assert_eq!(flat.len(), 4);
        assert_eq!(flat[0].0, "root");
    }

    #[test]
    fn descriptor_choice_selection() {
        let choices = vec![
            Choice::new("Enabled", "true"),
            Choice::new("Disabled", "false"),
        ];
        assert_eq!(choice_index_for_value(&choices, "true"), Some(0));
        assert_eq!(choice_index_for_value(&choices, " false "), Some(1));
        assert_eq!(choice_index_for_value(&choices, "\"true\""), Some(0));
        assert_eq!(choice_index_for_value(&choices, "maybe"), None);

        let closed = FieldDescriptor::default()
            .selection_policy("closed_enum")
            .value_kind("enum");
        let plan = plan_editor(&closed, &choices, "\"true\"");
        assert_eq!(plan.kind, EditorKind::ClosedEnum);
        assert_eq!(plan.current_choice_index, Some(0));
        assert!(!plan.allow_raw);
        assert!(!plan.start_in_raw);

        let mut closed_raw = closed.clone();
        closed_raw.raw_fallback = true;
        let plan = plan_editor(&closed_raw, &choices, "customValue");
        assert_eq!(plan.kind, EditorKind::ClosedEnum);
        assert!(plan.allow_raw);
        assert!(plan.start_in_raw);
        assert_eq!(plan.current_choice_index, Some(0));

        let bool_desc = FieldDescriptor::default().value_kind("bool");
        let plan = plan_editor(&bool_desc, &[], "false");
        assert_eq!(plan.kind, EditorKind::Bool);
        assert_eq!(plan.choices.len(), 2);
        assert_eq!(plan.current_choice_index, Some(1));
        assert!(!plan.start_in_raw);

        let suggestions_desc = FieldDescriptor::default()
            .selection_policy("suggestions_only")
            .value_kind("string");
        let plan = plan_editor(&suggestions_desc, &[Choice::new("nixos", "nixos")], "\"x\"");
        assert_eq!(plan.kind, EditorKind::Suggestions);
        assert!(plan.allow_raw);
        assert_eq!(plan.current_choice_index, None);

        let raw_desc = FieldDescriptor::default()
            .selection_policy("raw_expression")
            .value_kind("expression");
        let plan = plan_editor(&raw_desc, &choices, "a + b");
        assert_eq!(plan.kind, EditorKind::Raw);
        assert!(plan.allow_raw);
    }

    #[test]
    fn binding_groups_and_expression_groups() {
        let bindings = vec![
            BindingInfo {
                name: "self".into(),
                kind: "module_arg".into(),
                ..Default::default()
            },
            BindingInfo {
                name: "pkgs".into(),
                kind: "module_arg".into(),
                ..Default::default()
            },
            BindingInfo {
                name: "builtins".into(),
                kind: "global".into(),
                ..Default::default()
            },
        ];
        let groups = group_bindings(&bindings);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, "global");
        assert_eq!(groups[1].0, "module_arg");
        assert_eq!(groups[1].1.len(), 2);

        let mut model = sample_model();
        model.nodes.push(ModelNode {
            id: "e1".into(),
            class: "expression".into(),
            kind: "call".into(),
            parent: Some("root".into()),
            ..Default::default()
        });
        model.nodes.push(ModelNode {
            id: "e2".into(),
            class: "expression".into(),
            kind: "list".into(),
            parent: Some("c1".into()),
            ..Default::default()
        });
        model.nodes.push(ModelNode {
            id: "e3".into(),
            class: "expression".into(),
            kind: "reference".into(),
            parent: Some("root".into()),
            ..Default::default()
        });
        let groups = expressions_by_parent(&model);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0.as_deref(), Some("root"));
        assert_eq!(groups[0].1.len(), 2);
        assert_eq!(groups[1].0.as_deref(), Some("c1"));
    }

    #[test]
    fn overview_layout_and_hit_testing() {
        let nodes = vec![
            OverviewNode {
                id: "root".into(),
                label: "flake.nix".into(),
                kind: "root_flake".into(),
                ..Default::default()
            },
            OverviewNode {
                id: "f1".into(),
                label: "nix/module.nix".into(),
                kind: "source_file".into(),
                ..Default::default()
            },
            OverviewNode {
                id: "l1".into(),
                label: "flake.lock".into(),
                kind: "lock_file".into(),
                ..Default::default()
            },
            OverviewNode {
                id: "f2".into(),
                label: "package.nix".into(),
                kind: "source_file".into(),
                ..Default::default()
            },
        ];
        let boxes = overview_layout(&nodes, Some("root"));
        assert_eq!(boxes.len(), 4);
        assert_eq!(boxes[0].column, 0);
        assert_eq!(boxes[1].column, 1);
        assert_eq!(boxes[1].row, 0);
        assert_eq!(boxes[2].column, 2);
        assert_eq!(boxes[3].column, 1);
        assert_eq!(boxes[3].row, 1);
        assert!(boxes[1].x > boxes[0].x);
        assert!(boxes[2].x > boxes[1].x);
        assert_eq!(
            hit_test_layout(&boxes, boxes[1].x + 5.0, boxes[1].y + 5.0),
            Some("f1")
        );
        assert_eq!(hit_test_layout(&boxes, 0.0, 0.0), None);
        // Deterministic across calls.
        assert_eq!(boxes, overview_layout(&nodes, Some("root")));
    }

    #[test]
    fn overview_filters_and_focus() {
        let mut overview = FileOverview::default();
        overview.root = "root".into();
        overview.nodes = vec![
            OverviewNode {
                id: "root".into(),
                label: "flake.nix".into(),
                kind: "root_flake".into(),
                path: Some("flake.nix".into()),
                ..Default::default()
            },
            OverviewNode {
                id: "a".into(),
                label: "a.nix".into(),
                kind: "source_file".into(),
                path: Some("a.nix".into()),
                ..Default::default()
            },
            OverviewNode {
                id: "b".into(),
                label: "b.nix".into(),
                kind: "source_file".into(),
                path: Some("b.nix".into()),
                ..Default::default()
            },
        ];
        overview.edges = vec![
            OverviewEdge {
                id: "e1".into(),
                source: "root".into(),
                target: "a".into(),
                kind: "import".into(),
                ..Default::default()
            },
            OverviewEdge {
                id: "e2".into(),
                source: "root".into(),
                target: "b".into(),
                kind: "path_reference".into(),
                ..Default::default()
            },
        ];
        let mut filters = BTreeMap::new();
        filters.insert("import".to_string(), true);
        filters.insert("path_reference".to_string(), false);
        let (nodes, edges) = filter_overview(&overview, &filters, false, None, Path::new("/repo"));
        assert_eq!(nodes.len(), 3);
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].id, "e1");

        let (nodes, edges) = filter_overview(
            &overview,
            &BTreeMap::new(),
            true,
            Some("a.nix"),
            Path::new("/repo"),
        );
        assert_eq!(nodes.len(), 2);
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].id, "e1");
    }

    #[test]
    fn semantic_fields_split_outputs_and_options() {
        let mut model = sample_model();
        model.nodes.push(ModelNode {
            id: "o1".into(),
            class: "field_row".into(),
            kind: "binding".into(),
            attr_path: vec!["outputs".into(), "packages".into()],
            ..Default::default()
        });
        model.nodes.push(ModelNode {
            id: "op1".into(),
            class: "field_row".into(),
            kind: "binding".into(),
            attr_path: vec![
                "options".into(),
                "programs".into(),
                "demo".into(),
                "enable".into(),
            ],
            ..Default::default()
        });
        let fields = semantic_fields(&model);
        assert_eq!(fields.outputs.len(), 1);
        assert_eq!(semantic_path(fields.outputs[0]), "outputs.packages");
        assert_eq!(fields.options.len(), 1);
        assert_eq!(
            semantic_path(fields.options[0]),
            "options.programs.demo.enable"
        );
    }

    #[test]
    fn span_slicing_and_output_truncation() {
        let source = "héllo\nworld";
        // 'é' is two bytes; a span splitting it should still be clamped safely.
        assert_eq!(slice_span(source, Span::new(0, 1)), "h");
        assert_eq!(slice_span(source, Span::new(0, source.len())), source);
        assert_eq!(byte_to_char_offset(source, 3), 2);
        assert_eq!(truncate_output("short", 20), "short");
        let long = "a".repeat(50);
        let bounded = truncate_output(&long, 10);
        assert!(bounded.starts_with("aaaaaaaaaa"));
        assert!(bounded.contains("truncated"));
    }

    #[test]
    fn drop_relative_path_handles_repo_relative_and_absolute() {
        let root = Path::new("/repo");
        assert_eq!(
            drop_relative_path(root, "nix/module.nix", "package.nix"),
            "../package.nix"
        );
        assert_eq!(
            drop_relative_path(root, "nix/module.nix", "/repo/nix/sub/a.nix"),
            "./sub/a.nix"
        );
        assert_eq!(
            drop_relative_path(root, "flake.nix", "file:///repo/nix/module.nix"),
            "./nix/module.nix"
        );
    }

    #[test]
    fn file_filtering_excludes_lock_and_data_files() {
        assert!(is_nix_source("flake.nix"));
        assert!(is_nix_source("nix/module.nix"));
        assert!(!is_nix_source("flake.lock"));
        assert!(!is_nix_source("README.md"));
        assert!(!is_nix_source(""));
        let files = filter_nix_files(vec![
            "flake.nix".to_string(),
            "flake.lock".to_string(),
            "README.md".to_string(),
            "nix/module.nix".to_string(),
            "package.nix".to_string(),
        ]);
        assert_eq!(
            files,
            vec![
                "flake.nix".to_string(),
                "nix/module.nix".to_string(),
                "package.nix".to_string()
            ]
        );
    }

    #[test]
    fn old_editor_tab_names_fall_back_to_canvas() {
        assert_eq!(normalize_editor_tab(Some("Canvas")), "Canvas");
        assert_eq!(normalize_editor_tab(Some("Raw text")), "Raw text");
        for old in [
            None,
            Some("Structure"),
            Some("Expression"),
            Some("Overview"),
            Some("Project"),
            Some("Actions"),
            Some(""),
        ] {
            assert_eq!(normalize_editor_tab(old), "Canvas", "old tab {old:?}");
        }
    }

    #[test]
    fn overview_node_action_routes_files_and_lock_nodes() {
        let files = vec!["flake.nix".to_string(), "nix/module.nix".to_string()];
        let repo = Path::new("/repo");
        let file_node = OverviewNode {
            id: "nix/module.nix".into(),
            label: "module.nix".into(),
            kind: "file".into(),
            path: Some("nix/module.nix".into()),
            ..Default::default()
        };
        assert_eq!(
            overview_node_action(&file_node, repo, &files),
            Some(OverviewAction::OpenFile("nix/module.nix".into()))
        );
        let flake_node = OverviewNode {
            id: "flake.nix".into(),
            label: "flake.nix".into(),
            kind: "flake".into(),
            path: Some("flake.nix".into()),
            ..Default::default()
        };
        assert_eq!(
            overview_node_action(&flake_node, repo, &files),
            Some(OverviewAction::OpenFile("flake.nix".into()))
        );
        let lock_file = OverviewNode {
            id: "flake.lock".into(),
            label: "flake.lock".into(),
            kind: "lock_file".into(),
            path: Some("flake.lock".into()),
            ..Default::default()
        };
        assert_eq!(
            overview_node_action(&lock_file, repo, &files),
            Some(OverviewAction::OpenProject)
        );
        let lock_node = OverviewNode {
            id: "lock:nixpkgs".into(),
            label: "nixpkgs".into(),
            kind: "lock_node".into(),
            path: Some("flake.lock".into()),
            ..Default::default()
        };
        assert_eq!(
            overview_node_action(&lock_node, repo, &files),
            Some(OverviewAction::OpenProject)
        );
        let external = OverviewNode {
            id: "ext:foo".into(),
            label: "foo".into(),
            kind: "external_input".into(),
            path: None,
            ..Default::default()
        };
        assert_eq!(overview_node_action(&external, repo, &files), None);
    }

    #[test]
    fn list_element_context_finds_parent_and_position() {
        let mut model = sample_model();
        model.nodes.push(ModelNode {
            id: "list".into(),
            class: "expression".into(),
            kind: "list".into(),
            parent: Some("root".into()),
            children: vec!["el0".into(), "el1".into()],
            ..Default::default()
        });
        model.nodes.push(ModelNode {
            id: "el0".into(),
            class: "expression".into(),
            kind: "string".into(),
            parent: Some("list".into()),
            ..Default::default()
        });
        model.nodes.push(ModelNode {
            id: "el1".into(),
            class: "expression".into(),
            kind: "ident".into(),
            parent: Some("list".into()),
            ..Default::default()
        });
        assert_eq!(
            list_element_context(&model, "el0"),
            Some(("list".to_string(), 0, 2))
        );
        assert_eq!(
            list_element_context(&model, "el1"),
            Some(("list".to_string(), 1, 2))
        );
        assert_eq!(list_element_context(&model, "f1"), None);
    }

    #[test]
    fn milestones_state_defaults_are_empty() {
        let model = DocumentModel {
            scopes: vec![ScopeInfo {
                id: "s0".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(model.visible_bindings("s0").is_empty());
        let _ = FactMeta::default();
    }
}
