use serde::{Deserialize, Serialize};

pub const CLASS_CONTAINER: &str = "container";
pub const CLASS_FIELD_ROW: &str = "field_row";
pub const CLASS_EXPRESSION: &str = "expression";

pub const KIND_LITERAL_ATTRSET: &str = "literal_attrset";
pub const KIND_VIRTUAL_CONTAINER: &str = "virtual_container";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    pub fn contains(&self, offset: usize) -> bool {
        offset >= self.start && offset < self.end
    }

    pub fn contains_span(&self, other: Span) -> bool {
        other.start >= self.start && other.end <= self.end
    }

    pub fn union(&self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum FactState {
    #[default]
    Ready,
    Loading,
    Partial,
    Stale,
    Unavailable,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceSource {
    #[default]
    Syntax,
    StaticAnalysis,
    LockFile,
    Nixd,
    Catalog,
    Evaluation,
    Runtime,
    ExternalTool,
    Derived,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Contributor {
    #[serde(default)]
    pub file: Option<String>,
    pub span: Span,
    #[serde(default)]
    pub role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FactMeta {
    pub source: ProvenanceSource,
    pub state: FactState,
    #[serde(default)]
    pub version_key: Option<String>,
    #[serde(default)]
    pub refresh: Option<String>,
    #[serde(default)]
    pub contributors: Vec<Contributor>,
    #[serde(default)]
    pub detail: Option<String>,
}

impl Default for FactMeta {
    fn default() -> Self {
        Self {
            source: ProvenanceSource::Syntax,
            state: FactState::Ready,
            version_key: None,
            refresh: None,
            contributors: Vec::new(),
            detail: None,
        }
    }
}

impl FactMeta {
    pub fn syntax() -> Self {
        Self::default()
    }

    pub fn with_source(source: ProvenanceSource) -> Self {
        Self {
            source,
            ..Self::default()
        }
    }

    pub fn state(mut self, state: FactState) -> Self {
        self.state = state;
        self
    }

    pub fn version(mut self, version_key: impl Into<String>) -> Self {
        self.version_key = Some(version_key.into());
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Choice {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub deprecated: bool,
}

impl Choice {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            ..Self::default()
        }
    }

    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct FieldDescriptor {
    #[serde(default)]
    pub value_kind: Option<String>,
    #[serde(default)]
    pub source_form: Option<String>,
    #[serde(default)]
    pub structural_role: Option<String>,
    #[serde(default)]
    pub selection_policy: Option<String>,
    #[serde(default)]
    pub validation: Option<String>,
    #[serde(default)]
    pub ordering: Option<String>,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub comment_anchor: Option<Span>,
    #[serde(default)]
    pub schema_source: Option<String>,
    #[serde(default)]
    pub schema_version: Option<String>,
    #[serde(default)]
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub raw_fallback: bool,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
}

impl FieldDescriptor {
    pub fn value_kind(mut self, kind: impl Into<String>) -> Self {
        self.value_kind = Some(kind.into());
        self
    }

    pub fn source_form(mut self, form: impl Into<String>) -> Self {
        self.source_form = Some(form.into());
        self
    }

    pub fn structural_role(mut self, role: impl Into<String>) -> Self {
        self.structural_role = Some(role.into());
        self
    }

    pub fn selection_policy(mut self, policy: impl Into<String>) -> Self {
        self.selection_policy = Some(policy.into());
        self
    }

    pub fn schema_source(mut self, source: impl Into<String>) -> Self {
        self.schema_source = Some(source.into());
        self
    }

    pub fn schema_version(mut self, version: impl Into<String>) -> Self {
        self.schema_version = Some(version.into());
        self
    }

    pub fn choices(mut self, choices: Vec<Choice>) -> Self {
        self.choices = choices;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BindingInfo {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub span: Option<Span>,
    #[serde(default)]
    pub source_form: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScopeInfo {
    pub id: String,
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub bindings: Vec<BindingInfo>,
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelNode {
    pub id: String,
    pub class: String,
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub attr_path: Vec<String>,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub children: Vec<String>,
    pub span: Span,
    #[serde(default)]
    pub key_span: Option<Span>,
    #[serde(default)]
    pub value_span: Option<Span>,
    #[serde(default)]
    pub value_text: Option<String>,
    #[serde(default)]
    pub is_leaf: Option<bool>,
    #[serde(default)]
    pub params: Vec<String>,
    #[serde(default)]
    pub scope_id: Option<String>,
    #[serde(default)]
    pub comments: Vec<String>,
    #[serde(default)]
    pub comment_anchor: Option<Span>,
    #[serde(default)]
    pub comment_block_span: Option<Span>,
    #[serde(default)]
    pub editable: bool,
    #[serde(default)]
    pub descriptor: FieldDescriptor,
    #[serde(default)]
    pub diagnostics: Vec<String>,
    #[serde(default)]
    pub meta: FactMeta,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub callee: Option<String>,
    #[serde(default)]
    pub is_dynamic: bool,
}

impl ModelNode {
    pub fn is_container(&self) -> bool {
        self.class == CLASS_CONTAINER
    }

    pub fn is_field_row(&self) -> bool {
        self.class == CLASS_FIELD_ROW
    }

    pub fn is_expression(&self) -> bool {
        self.class == CLASS_EXPRESSION
    }

    pub fn is_leaf_container(&self) -> bool {
        self.class == CLASS_CONTAINER && self.is_leaf == Some(true)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProjectionLink {
    pub id: String,
    pub source: String,
    pub target: String,
    pub kind: String,
    pub view: String,
    #[serde(default)]
    pub source_anchors: Vec<Span>,
    #[serde(default)]
    pub version_key: Option<String>,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DocumentModel {
    pub file: String,
    pub hash: String,
    pub source: String,
    pub root: String,
    #[serde(default)]
    pub nodes: Vec<ModelNode>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<ScopeInfo>,
    #[serde(default)]
    pub links: Vec<ProjectionLink>,
    #[serde(default)]
    pub schema_version: Option<String>,
}

impl DocumentModel {
    pub fn node(&self, id: &str) -> Option<&ModelNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut ModelNode> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn root_node(&self) -> Option<&ModelNode> {
        self.node(&self.root)
    }

    pub fn fields_by_path(&self, path: &[&str]) -> Vec<&ModelNode> {
        self.nodes
            .iter()
            .filter(|node| {
                node.class == CLASS_FIELD_ROW
                    && node.attr_path.len() == path.len()
                    && node
                        .attr_path
                        .iter()
                        .zip(path.iter())
                        .all(|(left, right)| left == right)
            })
            .collect()
    }

    pub fn containers_by_path(&self, path: &[&str], kind: Option<&str>) -> Vec<&ModelNode> {
        self.nodes
            .iter()
            .filter(|node| {
                node.class == CLASS_CONTAINER
                    && node.attr_path.len() == path.len()
                    && node
                        .attr_path
                        .iter()
                        .zip(path.iter())
                        .all(|(left, right)| left == right)
                    && kind.map(|wanted| node.kind == wanted).unwrap_or(true)
            })
            .collect()
    }

    pub fn visible_bindings(&self, scope_id: &str) -> Vec<BindingInfo> {
        let mut chain = Vec::new();
        let mut cursor = Some(scope_id.to_string());
        while let Some(id) = cursor {
            let Some(scope) = self.scopes.iter().find(|scope| scope.id == id) else {
                break;
            };
            chain.push(scope);
            cursor = scope.parent.clone();
        }
        let mut bindings = Vec::new();
        for scope in chain.into_iter().rev() {
            for binding in &scope.bindings {
                if !bindings
                    .iter()
                    .any(|existing: &BindingInfo| existing.name == binding.name)
                {
                    bindings.push(binding.clone());
                }
            }
        }
        if let Some(root) = self.root_node() {
            for tag in &root.tags {
                if let Some(input) = tag.strip_prefix("flake_input:") {
                    if !bindings.iter().any(|existing| existing.name == input) {
                        bindings.push(BindingInfo {
                            name: input.to_string(),
                            kind: "flake_input".to_string(),
                            detail: Some("flake input".to_string()),
                            span: None,
                            source_form: Some("flake_input".to_string()),
                        });
                    }
                }
            }
        }
        bindings
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OverviewNode {
    pub id: String,
    pub label: String,
    pub kind: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OverviewEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub kind: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub unresolved: bool,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FileOverview {
    pub root: String,
    #[serde(default)]
    pub nodes: Vec<OverviewNode>,
    #[serde(default)]
    pub edges: Vec<OverviewEdge>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LockNode {
    pub id: String,
    pub label: String,
    pub kind: String,
    #[serde(default)]
    pub original: Option<serde_json::Value>,
    #[serde(default)]
    pub locked: Option<serde_json::Value>,
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default)]
    pub freshness: Option<String>,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(default)]
    pub source_span: Option<Span>,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LockEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub kind: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub follows: bool,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LockFreshness {
    pub state: String,
    #[serde(default)]
    pub details: Vec<String>,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LockGraph {
    #[serde(default)]
    pub version: Option<u64>,
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub nodes: Vec<LockNode>,
    #[serde(default)]
    pub edges: Vec<LockEdge>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
    #[serde(default)]
    pub raw: String,
    #[serde(default)]
    pub freshness: LockFreshness,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct EffectDomain {
    pub domain: String,
    #[serde(default)]
    pub modes: Vec<String>,
}

impl EffectDomain {
    pub fn new(domain: impl Into<String>, modes: &[&str]) -> Self {
        Self {
            domain: domain.into(),
            modes: modes.iter().map(|mode| mode.to_string()).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ActionSpec {
    pub id: String,
    pub label: String,
    pub tool: String,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub effect_domains: Vec<EffectDomain>,
    #[serde(default)]
    pub mutating: bool,
    #[serde(default)]
    pub confirmation: String,
    #[serde(default)]
    pub evaluation_policy: Option<String>,
    #[serde(default)]
    pub output_policy: String,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub schema_source: Option<String>,
    #[serde(default)]
    pub schema_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DerivedValue {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub meta: FactMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ActionResult {
    pub action_id: String,
    pub state: String,
    #[serde(default)]
    pub allowed: bool,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub stdout: String,
    #[serde(default)]
    pub stderr: String,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub derived: Vec<DerivedValue>,
    #[serde(default)]
    pub blocked_reason: Option<String>,
    #[serde(default)]
    pub effect_domains: Vec<EffectDomain>,
    #[serde(default)]
    pub confirmation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct TextSplice {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EditPreview {
    pub file: String,
    pub base_hash: String,
    pub description: String,
    #[serde(default)]
    pub before: String,
    #[serde(default)]
    pub after: String,
    #[serde(default)]
    pub diff: String,
    #[serde(default)]
    pub splices: Vec<TextSplice>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct FactStatus {
    pub state: FactState,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub version_key: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_math() {
        let left = Span::new(2, 8);
        let right = Span::new(5, 12);
        assert_eq!(left.union(right), Span::new(2, 12));
        assert!(left.contains(2));
        assert!(left.contains(7));
        assert!(!left.contains(8));
        assert!(left.contains_span(Span::new(3, 7)));
    }

    #[test]
    fn document_visible_bindings_follow_parent_scopes() {
        let model = DocumentModel {
            file: "flake.nix".into(),
            root: "root".into(),
            nodes: vec![ModelNode {
                id: "root".into(),
                tags: vec!["flake_input:nixpkgs".into()],
                ..Default::default()
            }],
            scopes: vec![
                ScopeInfo {
                    id: "s0".into(),
                    bindings: vec![BindingInfo {
                        name: "builtins".into(),
                        kind: "global".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                ScopeInfo {
                    id: "s1".into(),
                    parent: Some("s0".into()),
                    bindings: vec![BindingInfo {
                        name: "self".into(),
                        kind: "module_arg".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let names: Vec<String> = model
            .visible_bindings("s1")
            .into_iter()
            .map(|binding| binding.name)
            .collect();
        assert!(names.contains(&"builtins".to_string()));
        assert!(names.contains(&"self".to_string()));
        assert!(names.contains(&"nixpkgs".to_string()));
    }
}
