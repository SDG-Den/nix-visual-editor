use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelNode {
    pub id: String,
    pub class: String,
    pub kind: String,
    pub label: String,
    pub name: Option<String>,
    pub attr_path: Vec<String>,
    pub parent: Option<String>,
    pub role: Option<String>,
    pub span: Span,
    pub key_span: Option<Span>,
    pub value_span: Option<Span>,
    pub is_leaf: Option<bool>,
    pub editable: bool,
    pub source_form: Option<String>,
    pub value_kind: Option<String>,
    pub value_text: Option<String>,
    pub params: Option<Vec<String>>,
    pub comments: Vec<String>,
    pub diagnostics: Vec<String>,
    pub children: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelLink {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub target: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentModel {
    pub file: String,
    pub hash: String,
    pub source: String,
    pub root: String,
    pub nodes: Vec<ModelNode>,
    pub links: Vec<ModelLink>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverviewNode {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverviewEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub unresolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOverview {
    pub root: String,
    pub nodes: Vec<OverviewNode>,
    pub edges: Vec<OverviewEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub original: Option<serde_json::Value>,
    pub locked: Option<serde_json::Value>,
    pub inputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockGraph {
    pub version: Option<u64>,
    pub root: Option<String>,
    pub nodes: Vec<LockNode>,
    pub edges: Vec<ModelLink>,
    pub diagnostics: Vec<String>,
}
