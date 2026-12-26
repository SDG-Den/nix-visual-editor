use crate::util;
use nve_model::{
    DocumentModel, ModelNode, CLASS_CONTAINER, CLASS_EXPRESSION, CLASS_FIELD_ROW,
    KIND_LITERAL_ATTRSET,
};
use std::collections::{HashMap, HashSet};

pub const CANVAS_MARGIN_X: f64 = 40.0;
pub const CANVAS_MARGIN_Y: f64 = 40.0;
pub const CANVAS_COLUMN_GAP: f64 = 64.0;
pub const CANVAS_ROW_GAP: f64 = 26.0;
pub const CONTAINER_WIDTH: f64 = 350.0;
pub const CONTAINER_HEADER_HEIGHT: f64 = 48.0;
pub const CONTAINER_PADDING: f64 = 12.0;
pub const FIELD_GAP: f64 = 6.0;
pub const EXPRESSION_HEADER_HEIGHT: f64 = 26.0;
pub const MIN_ZOOM: f64 = 0.12;
pub const MAX_ZOOM: f64 = 2.5;
pub const MAX_FIT_ZOOM: f64 = 1.0;
pub const LINE_HEIGHT: f64 = 14.0;
pub const COMMENT_LINE_HEIGHT: f64 = 15.0;
pub const FIELD_TITLE_HEIGHT: f64 = 22.0;
pub const FIELD_CHIPS_HEIGHT: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    #[allow(dead_code)]
    pub fn center_x(&self) -> f64 {
        self.x + self.width / 2.0
    }

    pub fn center_y(&self) -> f64 {
        self.y + self.height / 2.0
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }

    pub fn union(&self, other: Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Rect::new(x, y, right - x, bottom - y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EdgeKind {
    Containment,
    FieldValue,
    Application,
    ListMembership,
    ImportReference,
    ScopeReference,
}

impl EdgeKind {
    pub const ALL: [EdgeKind; 6] = [
        EdgeKind::Containment,
        EdgeKind::FieldValue,
        EdgeKind::Application,
        EdgeKind::ListMembership,
        EdgeKind::ImportReference,
        EdgeKind::ScopeReference,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EdgeKind::Containment => "containment",
            EdgeKind::FieldValue => "field / value",
            EdgeKind::Application => "expression / application",
            EdgeKind::ListMembership => "list membership",
            EdgeKind::ImportReference => "import / reference",
            EdgeKind::ScopeReference => "scope / reference",
        }
    }

    pub fn is_dashed(self) -> bool {
        matches!(self, EdgeKind::ImportReference | EdgeKind::ScopeReference)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasNodeKind {
    Container,
    Expression,
}

#[derive(Debug, Clone)]
pub struct CanvasField {
    pub id: String,
    pub rect: Rect,
    pub label: String,
    pub value_kind: Option<String>,
    pub source_form: Option<String>,
    pub selection_policy: Option<String>,
    pub preview_lines: Vec<String>,
    pub comment_lines: Vec<String>,
    pub diagnostics: Vec<String>,
    pub editable: bool,
    pub dynamic: bool,
    pub read_only_reason: Option<String>,
}

impl CanvasField {
    pub fn chips(&self) -> Vec<String> {
        let mut chips = Vec::new();
        if let Some(kind) = self.value_kind.as_ref().filter(|value| !value.is_empty()) {
            chips.push(format!("kind:{kind}"));
        }
        if let Some(form) = self.source_form.as_ref().filter(|value| !value.is_empty()) {
            chips.push(format!("form:{form}"));
        }
        if let Some(policy) = self
            .selection_policy
            .as_ref()
            .filter(|value| !value.is_empty())
        {
            chips.push(format!("select:{policy}"));
        }
        chips
    }
}

#[derive(Debug, Clone)]
pub struct CanvasNode {
    pub id: String,
    pub kind: CanvasNodeKind,
    /// Full node bounds including the comment strip above the card.
    pub rect: Rect,
    /// Visible card/panel bounds.
    pub card_rect: Rect,
    /// Header area (container header, or expression header strip).
    pub header_rect: Rect,
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub leaf: bool,
    pub collapsed: bool,
    pub hidden_count: usize,
    pub comment_lines: Vec<String>,
    pub diagnostics: Vec<String>,
    pub fields: Vec<CanvasField>,
    pub expr_kind: Option<String>,
    pub is_list: bool,
    pub compact_literal: bool,
    pub preview_lines: Vec<String>,
    pub editable: bool,
}

impl CanvasNode {
    pub fn is_container(&self) -> bool {
        self.kind == CanvasNodeKind::Container
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasEdge {
    pub source: String,
    pub target: String,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasHitKind {
    Field,
    ContainerHeader,
    ContainerBody,
    Expression,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasHit {
    pub id: String,
    pub kind: CanvasHitKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasDropTarget {
    Field(String),
    ContainerHeader(String),
}

#[derive(Debug, Clone, Default)]
pub struct CanvasGraph {
    pub nodes: Vec<CanvasNode>,
    pub edges: Vec<CanvasEdge>,
    pub bounds: Rect,
}

impl CanvasGraph {
    pub fn node(&self, id: &str) -> Option<&CanvasNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn field(&self, id: &str) -> Option<&CanvasField> {
        self.nodes
            .iter()
            .flat_map(|node| node.fields.iter())
            .find(|field| field.id == id)
    }

    #[allow(dead_code)]
    pub fn fields(&self) -> impl Iterator<Item = &CanvasField> {
        self.nodes.iter().flat_map(|node| node.fields.iter())
    }

    pub fn rect_for(&self, id: &str) -> Option<Rect> {
        if let Some(field) = self.field(id) {
            return Some(field.rect);
        }
        self.node(id).map(|node| node.card_rect)
    }

    pub fn edge_anchor(&self, id: &str) -> Option<Rect> {
        self.rect_for(id)
    }

    pub fn hit_test(&self, x: f64, y: f64) -> Option<CanvasHit> {
        for node in self.nodes.iter().rev() {
            if let Some(field) = node.fields.iter().find(|field| field.rect.contains(x, y)) {
                return Some(CanvasHit {
                    id: field.id.clone(),
                    kind: CanvasHitKind::Field,
                });
            }
        }
        for node in self.nodes.iter().rev() {
            match node.kind {
                CanvasNodeKind::Expression => {
                    if node.card_rect.contains(x, y) || node.rect.contains(x, y) {
                        return Some(CanvasHit {
                            id: node.id.clone(),
                            kind: CanvasHitKind::Expression,
                        });
                    }
                }
                CanvasNodeKind::Container => {
                    if node.header_rect.contains(x, y) {
                        return Some(CanvasHit {
                            id: node.id.clone(),
                            kind: CanvasHitKind::ContainerHeader,
                        });
                    }
                    if node.card_rect.contains(x, y) || node.rect.contains(x, y) {
                        return Some(CanvasHit {
                            id: node.id.clone(),
                            kind: CanvasHitKind::ContainerBody,
                        });
                    }
                }
            }
        }
        None
    }

    pub fn drop_target(&self, x: f64, y: f64) -> Option<CanvasDropTarget> {
        for node in self.nodes.iter().rev() {
            if let Some(field) = node.fields.iter().find(|field| field.rect.contains(x, y)) {
                return Some(CanvasDropTarget::Field(field.id.clone()));
            }
        }
        for node in self.nodes.iter().rev() {
            if node.is_container() && node.header_rect.contains(x, y) {
                return Some(CanvasDropTarget::ContainerHeader(node.id.clone()));
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasTransform {
    pub zoom: f64,
    pub pan_x: f64,
    pub pan_y: f64,
}

impl Default for CanvasTransform {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 24.0,
            pan_y: 24.0,
        }
    }
}

impl CanvasTransform {
    #[allow(dead_code)]
    pub fn new(zoom: f64, pan_x: f64, pan_y: f64) -> Self {
        Self {
            zoom: clamp_zoom(zoom),
            pan_x,
            pan_y,
        }
    }

    #[allow(dead_code)]
    pub fn world_to_screen(&self, x: f64, y: f64) -> (f64, f64) {
        (x * self.zoom + self.pan_x, y * self.zoom + self.pan_y)
    }

    pub fn screen_to_world(&self, x: f64, y: f64) -> (f64, f64) {
        let zoom = if self.zoom.abs() < f64::EPSILON {
            1.0
        } else {
            self.zoom
        };
        ((x - self.pan_x) / zoom, (y - self.pan_y) / zoom)
    }

    pub fn zoom_around(&self, factor: f64, screen_x: f64, screen_y: f64) -> Self {
        let new_zoom = clamp_zoom(self.zoom * factor);
        let world = self.screen_to_world(screen_x, screen_y);
        Self {
            zoom: new_zoom,
            pan_x: screen_x - world.0 * new_zoom,
            pan_y: screen_y - world.1 * new_zoom,
        }
    }
}

pub fn clamp_zoom(zoom: f64) -> f64 {
    if !zoom.is_finite() {
        return 1.0;
    }
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

#[allow(dead_code)]
pub fn zoom_by(zoom: f64, factor: f64) -> f64 {
    clamp_zoom(zoom * factor)
}

pub fn fit_transform(
    bounds: Rect,
    viewport_width: f64,
    viewport_height: f64,
    padding: f64,
) -> CanvasTransform {
    let vw = viewport_width.max(1.0);
    let vh = viewport_height.max(1.0);
    let usable_w = (vw - padding * 2.0).max(1.0);
    let usable_h = (vh - padding * 2.0).max(1.0);
    let bw = bounds.width.max(1.0);
    let bh = bounds.height.max(1.0);
    let zoom = (usable_w / bw)
        .min(usable_h / bh)
        .min(MAX_FIT_ZOOM)
        .clamp(MIN_ZOOM, MAX_ZOOM);
    let pan_x = (vw - bounds.width * zoom) / 2.0 - bounds.x * zoom;
    let pan_y = (vh - bounds.height * zoom) / 2.0 - bounds.y * zoom;
    CanvasTransform { zoom, pan_x, pan_y }
}

/// Finds the nearest editable field row enclosing an expression node.
pub fn find_enclosing_editable_field(model: &DocumentModel, node_id: &str) -> Option<String> {
    let mut cursor = model.node(node_id)?.parent.clone();
    let mut guard = 0;
    while let Some(id) = cursor {
        guard += 1;
        if guard > 256 {
            break;
        }
        let node = model.node(&id)?;
        if node.class == CLASS_FIELD_ROW && node.editable {
            return Some(node.id.clone());
        }
        cursor = node.parent.clone();
    }
    None
}

/// View used when a file first opens. Large graphs open at a readable zoom
/// anchored to the top-left, while small graphs fit directly. The explicit
/// Fit button always fits the entire graph.
pub fn initial_transform(
    bounds: Rect,
    viewport_width: f64,
    viewport_height: f64,
    padding: f64,
) -> CanvasTransform {
    let fit = fit_transform(bounds, viewport_width, viewport_height, padding);
    if fit.zoom >= 0.4 {
        return fit;
    }
    let zoom = 0.62;
    CanvasTransform {
        zoom,
        pan_x: padding - bounds.x * zoom,
        pan_y: padding - bounds.y * zoom,
    }
}

pub fn toggle_container_collapsed(collapsed: &mut HashSet<String>, id: &str) -> bool {
    if collapsed.contains(id) {
        collapsed.remove(id);
        false
    } else {
        collapsed.insert(id.to_string());
        true
    }
}

pub fn expand_all(collapsed: &mut HashSet<String>) {
    collapsed.clear();
}

pub fn collapse_all(model: &DocumentModel, collapsed: &mut HashSet<String>) {
    collapsed.clear();
    for node in &model.nodes {
        if node.class == CLASS_CONTAINER {
            let root_container = model.root == node.id && node.is_container();
            if !root_container {
                collapsed.insert(node.id.clone());
            }
        }
    }
}

fn normalized_kind(kind: &str) -> String {
    kind.chars()
        .filter(|ch| *ch != '_' && *ch != '-' && *ch != ' ')
        .flat_map(|ch| ch.to_lowercase())
        .collect()
}

fn is_literal_scalar_kind(kind: &str, value_text: &str) -> bool {
    let normalized = normalized_kind(kind);
    if matches!(
        normalized.as_str(),
        "string" | "path" | "int" | "float" | "bool" | "null" | "regex" | "uri" | "literal"
    ) {
        return true;
    }
    normalized == "ident" && value_text.trim() == "null"
}

fn is_structural_kind(kind: &str) -> bool {
    let normalized = normalized_kind(kind);
    matches!(
        normalized.as_str(),
        "function"
            | "call"
            | "import"
            | "list"
            | "let"
            | "with"
            | "if"
            | "assert"
            | "apply"
            | "lambda"
            | "binop"
            | "unary"
            | "paren"
            | "wrapper"
    )
}

fn has_structural_descendant(
    model: &DocumentModel,
    node: &ModelNode,
    visiting: &mut HashSet<String>,
) -> bool {
    if node.is_container() || (node.class == CLASS_EXPRESSION && node.kind == "list") {
        return true;
    }
    if !visiting.insert(node.id.clone()) {
        return false;
    }
    let found = util::children_of(model, node)
        .into_iter()
        .any(|child| has_structural_descendant(model, child, visiting));
    visiting.remove(&node.id);
    found
}

pub fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let limit = max_chars.max(1);
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let cleaned = raw_line.trim();
        if cleaned.is_empty() {
            continue;
        }
        let chars: Vec<char> = cleaned.chars().collect();
        let mut start = 0;
        while start < chars.len() {
            let end = (start + limit).min(chars.len());
            let piece: String = chars[start..end].iter().collect();
            lines.push(piece);
            start = end;
        }
    }
    lines
}

pub fn preview_lines(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut lines = wrap_text(text, max_chars);
    if lines.is_empty() {
        lines.push(String::new());
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            let chars: Vec<char> = last.chars().collect();
            let keep = chars.len().saturating_sub(3);
            let mut shortened: String = chars[..keep].iter().collect();
            shortened.push_str("...");
            *last = shortened;
        }
    }
    lines
}

fn comment_lines(comments: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    for comment in comments {
        let display = util::comment_display(comment);
        let wrapped = wrap_text(&display, 52);
        if wrapped.is_empty() {
            lines.push(display);
        } else {
            lines.extend(wrapped);
        }
    }
    lines
}

fn read_only_reason(node: &ModelNode) -> Option<String> {
    if node.editable {
        return None;
    }
    Some(
        node.descriptor
            .detail
            .clone()
            .filter(|detail| !detail.trim().is_empty())
            .unwrap_or_else(|| {
                if node.descriptor.read_only {
                    "read-only field".to_string()
                } else {
                    "not editable in source".to_string()
                }
            }),
    )
}

fn expression_title(model: &DocumentModel, node: &ModelNode) -> (String, String) {
    if node.kind == "list" {
        let count = util::children_of(model, node).len();
        return (format!("{count} element(s)"), String::new());
    }
    let title = node
        .callee
        .clone()
        .filter(|callee| !callee.trim().is_empty())
        .or_else(|| node.name.clone().filter(|name| !name.trim().is_empty()))
        .or_else(|| node.label.clone().filter(|label| !label.is_empty()))
        .unwrap_or_default();
    let subtitle = if !node.params.is_empty() {
        format!("params: {}", node.params.join(", "))
    } else {
        String::new()
    };
    (title, subtitle)
}

struct ParentRef {
    parent_node_id: String,
    field_id: Option<String>,
    edge_kind: EdgeKind,
}

impl ParentRef {
    fn edge_source(&self) -> String {
        self.field_id
            .clone()
            .unwrap_or_else(|| self.parent_node_id.clone())
    }
}

struct LogicalNode {
    id: String,
    kind: CanvasNodeKind,
    parent_node_id: Option<String>,
    parent_field_id: Option<String>,
    title: String,
    subtitle: String,
    badge: String,
    leaf: bool,
    collapsed: bool,
    hidden_count: usize,
    comment_lines: Vec<String>,
    diagnostics: Vec<String>,
    fields: Vec<CanvasField>,
    expr_kind: Option<String>,
    is_list: bool,
    compact_literal: bool,
    preview_lines: Vec<String>,
    editable: bool,
    width: f64,
    card_height: f64,
    comment_height: f64,
    column: usize,
}

struct GraphBuilder<'a> {
    model: &'a DocumentModel,
    collapsed: &'a HashSet<String>,
    show_expressions: bool,
    logical: Vec<LogicalNode>,
    edges: Vec<CanvasEdge>,
    visited: HashSet<String>,
}

impl<'a> GraphBuilder<'a> {
    fn mark_hidden_descendants(&mut self, node: &ModelNode) {
        for child in util::children_of(self.model, node) {
            if !self.visited.insert(child.id.clone()) {
                continue;
            }
            self.mark_hidden_descendants(child);
        }
    }

    fn add_container(&mut self, node: &ModelNode, parent: Option<ParentRef>) {
        if !self.visited.insert(node.id.clone()) {
            return;
        }
        if let Some(parent) = &parent {
            self.edges.push(CanvasEdge {
                source: parent.edge_source(),
                target: node.id.clone(),
                kind: parent.edge_kind,
            });
        }
        let collapsed = self.collapsed.contains(&node.id);
        let children = util::children_of(self.model, node);
        let hidden_count = children.len();
        let comments = comment_lines(&node.comments);
        let comment_height = if comments.is_empty() {
            0.0
        } else {
            comments.len() as f64 * COMMENT_LINE_HEIGHT + 4.0
        };
        let logical_index = self.logical.len();
        self.logical.push(LogicalNode {
            id: node.id.clone(),
            kind: CanvasNodeKind::Container,
            parent_node_id: parent.as_ref().map(|p| p.parent_node_id.clone()),
            parent_field_id: parent.as_ref().and_then(|p| p.field_id.clone()),
            title: util::container_title(node),
            subtitle: if node.attr_path.is_empty() {
                "root attrset".to_string()
            } else {
                node.attr_path.join(".")
            },
            badge: if node.kind == KIND_LITERAL_ATTRSET {
                "attrset".to_string()
            } else {
                "virtual".to_string()
            },
            leaf: node.is_leaf_container(),
            collapsed,
            hidden_count: if collapsed { hidden_count } else { 0 },
            comment_lines: comments,
            diagnostics: node.diagnostics.clone(),
            fields: Vec::new(),
            expr_kind: None,
            is_list: false,
            compact_literal: false,
            preview_lines: Vec::new(),
            editable: node.editable,
            width: CONTAINER_WIDTH,
            card_height: CONTAINER_HEADER_HEIGHT + 26.0,
            comment_height,
            column: 0,
        });

        if collapsed {
            self.mark_hidden_descendants(node);
            return;
        }

        let mut fields: Vec<CanvasField> = Vec::new();
        for child in children {
            if child.class == CLASS_FIELD_ROW {
                let preview = util::field_value_text(self.model, child);
                let field_preview = preview_lines(&preview, 46, 3);
                let field_comments = comment_lines(&child.comments);
                let field = CanvasField {
                    id: child.id.clone(),
                    rect: Rect::default(),
                    label: util::field_label(child),
                    value_kind: child.descriptor.value_kind.clone(),
                    source_form: child.descriptor.source_form.clone(),
                    selection_policy: child.descriptor.selection_policy.clone(),
                    preview_lines: field_preview,
                    comment_lines: field_comments,
                    diagnostics: child.diagnostics.clone(),
                    editable: child.editable,
                    dynamic: child.is_dynamic,
                    read_only_reason: read_only_reason(child),
                };
                fields.push(field);
                for field_child in util::children_of(self.model, child) {
                    if field_child.is_container() {
                        self.add_container(
                            field_child,
                            Some(ParentRef {
                                parent_node_id: node.id.clone(),
                                field_id: Some(child.id.clone()),
                                edge_kind: EdgeKind::FieldValue,
                            }),
                        );
                    } else if field_child.class == CLASS_EXPRESSION {
                        let edge_kind = if field_child.kind == "import" {
                            EdgeKind::ImportReference
                        } else {
                            EdgeKind::FieldValue
                        };
                        self.add_expression(
                            field_child,
                            Some(ParentRef {
                                parent_node_id: node.id.clone(),
                                field_id: Some(child.id.clone()),
                                edge_kind,
                            }),
                            false,
                            false,
                        );
                    }
                }
            } else if child.is_container() {
                self.add_container(
                    child,
                    Some(ParentRef {
                        parent_node_id: node.id.clone(),
                        field_id: None,
                        edge_kind: EdgeKind::Containment,
                    }),
                );
            } else if child.class == CLASS_EXPRESSION {
                self.add_expression(
                    child,
                    Some(ParentRef {
                        parent_node_id: node.id.clone(),
                        field_id: None,
                        edge_kind: EdgeKind::Application,
                    }),
                    false,
                    false,
                );
            }
        }
        let mut field_y = CONTAINER_HEADER_HEIGHT;
        let mut fields_height = 0.0;
        for field in &mut fields {
            let height = canvas_field_height(field);
            field.rect = Rect::new(
                CONTAINER_PADDING,
                field_y,
                CONTAINER_WIDTH - CONTAINER_PADDING * 2.0,
                height,
            );
            field_y += height + FIELD_GAP;
            fields_height += height + FIELD_GAP;
        }
        let card_height = if fields.is_empty() {
            CONTAINER_HEADER_HEIGHT + 18.0
        } else {
            CONTAINER_HEADER_HEIGHT + fields_height + 4.0
        };
        let logical = &mut self.logical[logical_index];
        logical.fields = fields;
        logical.card_height = card_height;
    }

    fn add_expression(
        &mut self,
        node: &ModelNode,
        parent: Option<ParentRef>,
        is_root: bool,
        is_list_element: bool,
    ) {
        if !self.visited.insert(node.id.clone()) {
            return;
        }
        let value_text = util::field_value_text(self.model, node);
        let mut visiting = HashSet::new();
        let has_struct = has_structural_descendant(self.model, node, &mut visiting);
        let literal_scalar = is_literal_scalar_kind(&node.kind, &value_text) && !has_struct;
        let structural = has_struct || is_structural_kind(&node.kind);
        let include = if is_root {
            true
        } else if literal_scalar {
            is_list_element
        } else if is_list_element {
            true
        } else if self.show_expressions {
            true
        } else {
            structural
        };
        if !include {
            return;
        }
        if let Some(parent) = &parent {
            self.edges.push(CanvasEdge {
                source: parent.edge_source(),
                target: node.id.clone(),
                kind: parent.edge_kind,
            });
        }
        let kind = if node.kind.trim().is_empty() {
            "expression".to_string()
        } else {
            node.kind.clone()
        };
        let (title, subtitle) = expression_title(self.model, node);
        let comments = comment_lines(&node.comments);
        let comment_height = if comments.is_empty() {
            0.0
        } else {
            comments.len() as f64 * COMMENT_LINE_HEIGHT + 4.0
        };
        let compact_literal = literal_scalar && is_list_element;
        let preview = if compact_literal {
            preview_lines(&value_text, 22, 1)
        } else if node.kind == "list" {
            preview_lines(&value_text, 38, 2)
        } else {
            preview_lines(&value_text, 36, 3)
        };
        let width = if compact_literal {
            180.0
        } else {
            let longest = preview
                .iter()
                .chain(std::iter::once(&title))
                .map(|line| line.chars().count())
                .max()
                .unwrap_or(0);
            (200.0 + (longest as f64 * 2.0).min(100.0)).clamp(200.0, 300.0)
        };
        let card_height =
            12.0 + EXPRESSION_HEADER_HEIGHT + preview.len() as f64 * LINE_HEIGHT + 10.0;
        let logical = LogicalNode {
            id: node.id.clone(),
            kind: CanvasNodeKind::Expression,
            parent_node_id: parent.as_ref().map(|p| p.parent_node_id.clone()),
            parent_field_id: parent.as_ref().and_then(|p| p.field_id.clone()),
            title,
            subtitle,
            badge: kind.clone(),
            leaf: false,
            collapsed: false,
            hidden_count: 0,
            comment_lines: comments,
            diagnostics: node.diagnostics.clone(),
            fields: Vec::new(),
            expr_kind: Some(kind),
            is_list: node.kind == "list",
            compact_literal,
            preview_lines: preview,
            editable: node.editable,
            width,
            card_height,
            comment_height,
            column: 0,
        };
        self.logical.push(logical);

        for child in util::children_of(self.model, node) {
            if child.is_container() {
                let edge_kind = if node.kind == "list" {
                    EdgeKind::ListMembership
                } else {
                    EdgeKind::Application
                };
                self.add_container(
                    child,
                    Some(ParentRef {
                        parent_node_id: node.id.clone(),
                        field_id: None,
                        edge_kind,
                    }),
                );
            } else if child.class == CLASS_EXPRESSION {
                let edge_kind = if node.kind == "list" {
                    EdgeKind::ListMembership
                } else {
                    EdgeKind::Application
                };
                self.add_expression(
                    child,
                    Some(ParentRef {
                        parent_node_id: node.id.clone(),
                        field_id: None,
                        edge_kind,
                    }),
                    false,
                    node.kind == "list",
                );
            }
        }
    }

    fn finish(self) -> CanvasGraph {
        let GraphBuilder {
            mut logical,
            mut edges,
            ..
        } = self;
        let n = logical.len();
        if n == 0 {
            return CanvasGraph {
                nodes: Vec::new(),
                edges: Vec::new(),
                bounds: Rect::new(0.0, 0.0, 460.0, 260.0),
            };
        }
        let mut index_by_id: HashMap<String, usize> = HashMap::new();
        for (index, node) in logical.iter().enumerate() {
            index_by_id.insert(node.id.clone(), index);
        }
        for index in 0..n {
            let parent_column = logical[index]
                .parent_node_id
                .as_ref()
                .and_then(|id| index_by_id.get(id))
                .map(|parent_index| logical[*parent_index].column + 1)
                .unwrap_or(0);
            logical[index].column = parent_column;
        }
        // Recompute columns now that parent columns may depend on earlier nodes.
        for index in 0..n {
            let parent_column = logical[index]
                .parent_node_id
                .as_ref()
                .and_then(|id| index_by_id.get(id))
                .map(|parent_index| logical[*parent_index].column + 1)
                .unwrap_or(0);
            logical[index].column = parent_column;
        }
        let max_column = logical.iter().map(|node| node.column).max().unwrap_or(0);
        let mut column_widths = vec![0.0_f64; max_column + 1];
        for node in &logical {
            if node.width > column_widths[node.column] {
                column_widths[node.column] = node.width;
            }
        }
        let mut column_x = vec![0.0_f64; max_column + 1];
        let mut cursor_x = CANVAS_MARGIN_X;
        for column in 0..=max_column {
            column_x[column] = cursor_x;
            cursor_x += column_widths[column] + CANVAS_COLUMN_GAP;
        }
        let mut column_order: Vec<Vec<usize>> = vec![Vec::new(); max_column + 1];
        for (index, node) in logical.iter().enumerate() {
            column_order[node.column].push(index);
        }

        let mut out_nodes: Vec<CanvasNode> = logical
            .iter()
            .map(|node| CanvasNode {
                id: node.id.clone(),
                kind: node.kind,
                rect: Rect::default(),
                card_rect: Rect::default(),
                header_rect: Rect::default(),
                title: node.title.clone(),
                subtitle: node.subtitle.clone(),
                badge: node.badge.clone(),
                leaf: node.leaf,
                collapsed: node.collapsed,
                hidden_count: node.hidden_count,
                comment_lines: node.comment_lines.clone(),
                diagnostics: node.diagnostics.clone(),
                fields: node.fields.clone(),
                expr_kind: node.expr_kind.clone(),
                is_list: node.is_list,
                compact_literal: node.compact_literal,
                preview_lines: node.preview_lines.clone(),
                editable: node.editable,
            })
            .collect();

        let mut next_y = vec![CANVAS_MARGIN_Y; max_column + 1];
        let mut bounds = Rect::new(0.0, 0.0, 0.0, 0.0);
        let mut has_bounds = false;

        for column in 0..=max_column {
            for &index in &column_order[column] {
                let spec = &logical[index];
                let comment_height = spec.comment_height;
                let desired_y = if let Some(parent_id) = &spec.parent_node_id {
                    if let Some(&parent_index) = index_by_id.get(parent_id) {
                        let parent = &out_nodes[parent_index];
                        if let Some(field_id) = &spec.parent_field_id {
                            parent
                                .fields
                                .iter()
                                .find(|field| &field.id == field_id)
                                .map(|field| field.rect.y - comment_height)
                                .unwrap_or(parent.card_rect.y + 18.0)
                        } else {
                            parent.card_rect.y
                        }
                    } else {
                        CANVAS_MARGIN_Y
                    }
                } else {
                    CANVAS_MARGIN_Y
                };
                let y = next_y[column].max(desired_y).max(CANVAS_MARGIN_Y);
                let x = column_x[column];
                let card_rect = Rect::new(x, y + comment_height, spec.width, spec.card_height);
                let header_height = if spec.kind == CanvasNodeKind::Container {
                    CONTAINER_HEADER_HEIGHT
                } else {
                    EXPRESSION_HEADER_HEIGHT.min(spec.card_height)
                };
                let header_rect = Rect::new(x, card_rect.y, spec.width, header_height);
                let rect = Rect::new(x, y, spec.width, comment_height + spec.card_height);
                let node = &mut out_nodes[index];
                node.rect = rect;
                node.card_rect = card_rect;
                node.header_rect = header_rect;
                if node.kind == CanvasNodeKind::Container {
                    let mut field_y = card_rect.y + CONTAINER_HEADER_HEIGHT;
                    let field_x = card_rect.x + CONTAINER_PADDING;
                    let field_width = (spec.width - CONTAINER_PADDING * 2.0).max(40.0);
                    for field in &mut node.fields {
                        let height = canvas_field_height(field);
                        field.rect = Rect::new(field_x, field_y, field_width, height);
                        field_y += height + FIELD_GAP;
                    }
                }
                next_y[column] = y + rect.height + CANVAS_ROW_GAP;
                bounds = if has_bounds {
                    bounds.union(rect)
                } else {
                    has_bounds = true;
                    rect
                };
            }
        }
        let bounds = Rect::new(
            0.0,
            0.0,
            bounds.right() + CANVAS_MARGIN_X,
            bounds.bottom() + CANVAS_MARGIN_Y,
        );
        let mut valid_ids: HashSet<String> = HashSet::new();
        for node in &out_nodes {
            valid_ids.insert(node.id.clone());
            for field in &node.fields {
                valid_ids.insert(field.id.clone());
            }
        }
        edges.retain(|edge| valid_ids.contains(&edge.source) && valid_ids.contains(&edge.target));
        CanvasGraph {
            nodes: out_nodes,
            edges,
            bounds,
        }
    }
}

pub fn canvas_field_height(field: &CanvasField) -> f64 {
    8.0 + field.comment_lines.len() as f64 * COMMENT_LINE_HEIGHT
        + FIELD_TITLE_HEIGHT
        + FIELD_CHIPS_HEIGHT
        + field.preview_lines.len() as f64 * LINE_HEIGHT
        + 8.0
}

pub fn build_canvas_graph(
    model: &DocumentModel,
    collapsed: &HashSet<String>,
    show_expressions: bool,
) -> CanvasGraph {
    let mut builder = GraphBuilder {
        model,
        collapsed,
        show_expressions,
        logical: Vec::new(),
        edges: Vec::new(),
        visited: HashSet::new(),
    };
    if let Some(root) = model.root_node() {
        if root.is_container() {
            builder.add_container(root, None);
        } else if root.class == CLASS_EXPRESSION {
            builder.add_expression(root, None, true, false);
        }
    }
    let remaining_containers: Vec<String> = model
        .nodes
        .iter()
        .filter(|node| node.is_container() && !builder.visited.contains(&node.id))
        .map(|node| node.id.clone())
        .collect();
    for id in remaining_containers {
        if let Some(node) = model.node(&id) {
            builder.add_container(node, None);
        }
    }
    let mut graph = builder.finish();
    let mut reference_edges = Vec::new();
    for link in &model.links {
        let kind = link.kind.to_ascii_lowercase();
        let view = link.view.to_ascii_lowercase();
        let is_reference =
            kind.contains("reference") || kind.contains("scope") || view.contains("scope");
        if !is_reference {
            continue;
        }
        if graph.rect_for(&link.source).is_none() || graph.rect_for(&link.target).is_none() {
            continue;
        }
        let exists = graph.edges.iter().any(|edge| {
            edge.source == link.source
                && edge.target == link.target
                && edge.kind == EdgeKind::ScopeReference
        });
        if !exists {
            reference_edges.push(CanvasEdge {
                source: link.source.clone(),
                target: link.target.clone(),
                kind: EdgeKind::ScopeReference,
            });
        }
    }
    graph.edges.extend(reference_edges);
    graph
}

#[cfg(test)]
mod tests {
    use super::*;
    use nve_model::{FactMeta, FieldDescriptor, ProjectionLink};

    fn field(id: &str, container: &str, name: &str, path: &[&str], value: &str) -> ModelNode {
        ModelNode {
            id: id.into(),
            class: "field_row".into(),
            kind: "field_row".into(),
            name: Some(name.into()),
            attr_path: path.iter().map(|part| part.to_string()).collect(),
            parent: Some(container.into()),
            value_text: Some(value.into()),
            value_span: None,
            descriptor: FieldDescriptor::default()
                .value_kind("string")
                .source_form("quoted_string")
                .selection_policy("suggestions"),
            editable: true,
            comments: Vec::new(),
            diagnostics: Vec::new(),
            meta: FactMeta::default(),
            ..Default::default()
        }
    }

    fn sample_model() -> DocumentModel {
        let root = ModelNode {
            id: "root".into(),
            class: "container".into(),
            kind: "literal_attrset".into(),
            children: vec!["c1".into(), "f_scalar".into(), "list".into()],
            is_leaf: Some(false),
            editable: true,
            ..Default::default()
        };
        let c1 = ModelNode {
            id: "c1".into(),
            class: "container".into(),
            kind: "literal_attrset".into(),
            name: Some("meta".into()),
            attr_path: vec!["meta".into()],
            parent: Some("root".into()),
            children: vec!["f1".into()],
            is_leaf: Some(true),
            editable: true,
            ..Default::default()
        };
        let f1 = field(
            "f1",
            "c1",
            "description",
            &["meta", "description"],
            "\"hello\"",
        );
        let f_scalar = field(
            "f_scalar",
            "root",
            "description",
            &["description"],
            "\"root description\"",
        );
        let e_call = ModelNode {
            id: "e_call".into(),
            class: "expression".into(),
            kind: "call".into(),
            parent: Some("f_scalar".into()),
            children: vec!["e_callee".into(), "c_arg".into()],
            ..Default::default()
        };
        let e_callee = ModelNode {
            id: "e_callee".into(),
            class: "expression".into(),
            kind: "ident".into(),
            parent: Some("e_call".into()),
            value_text: Some("lib.mkDefault".into()),
            ..Default::default()
        };
        let c_arg = ModelNode {
            id: "c_arg".into(),
            class: "container".into(),
            kind: "literal_attrset".into(),
            name: Some("arg0".into()),
            attr_path: vec!["description".into(), "arg0".into()],
            parent: Some("e_call".into()),
            children: vec!["f_arg".into()],
            is_leaf: Some(true),
            editable: true,
            ..Default::default()
        };
        let f_arg = field(
            "f_arg",
            "c_arg",
            "enabled",
            &["description", "arg0", "enabled"],
            "true",
        );
        let list = ModelNode {
            id: "list".into(),
            class: "expression".into(),
            kind: "list".into(),
            parent: Some("root".into()),
            children: vec!["el_str".into(), "el_ident".into(), "el_container".into()],
            value_text: Some("[ \"a\" name { x = 1; } ]".into()),
            ..Default::default()
        };
        let el_str = ModelNode {
            id: "el_str".into(),
            class: "expression".into(),
            kind: "string".into(),
            parent: Some("list".into()),
            value_text: Some("\"a\"".into()),
            ..Default::default()
        };
        let el_ident = ModelNode {
            id: "el_ident".into(),
            class: "expression".into(),
            kind: "ident".into(),
            parent: Some("list".into()),
            value_text: Some("name".into()),
            ..Default::default()
        };
        let el_container = ModelNode {
            id: "el_container".into(),
            class: "container".into(),
            kind: "literal_attrset".into(),
            name: Some("element".into()),
            parent: Some("list".into()),
            children: vec!["f_x".into()],
            is_leaf: Some(true),
            editable: true,
            ..Default::default()
        };
        let f_x = field("f_x", "el_container", "x", &["x"], "1");
        DocumentModel {
            file: "sample.nix".into(),
            root: "root".into(),
            source: String::new(),
            nodes: vec![
                root,
                c1,
                f1,
                f_scalar,
                e_call,
                e_callee,
                c_arg,
                f_arg,
                list,
                el_str,
                el_ident,
                el_container,
                f_x,
            ],
            ..Default::default()
        }
    }

    #[test]
    fn graph_construction_builds_containers_fields_expressions_lists_and_edges() {
        let model = sample_model();
        let graph = build_canvas_graph(&model, &HashSet::new(), true);
        assert!(graph.node("root").unwrap().is_container());
        assert!(graph.node("c1").unwrap().leaf);
        assert_eq!(
            graph.node("e_call").unwrap().kind,
            CanvasNodeKind::Expression
        );
        assert!(graph.node("c_arg").unwrap().is_container());
        assert!(graph.node("list").unwrap().is_list);
        // literal scalar field values are inline and not separate expression nodes
        assert!(graph.node("f_scalar").is_none());
        // list elements include containers and expressions; literal scalar list element included
        assert!(graph.node("el_str").is_some());
        assert!(graph.node("el_ident").is_some());
        assert!(graph.node("el_container").is_some());
        let fields: Vec<&str> = graph.fields().map(|field| field.id.as_str()).collect();
        assert!(fields.contains(&"f1"));
        assert!(fields.contains(&"f_scalar"));
        assert!(fields.contains(&"f_arg"));
        assert_eq!(graph.field("f1").unwrap().label, "description");
        assert!(graph
            .edges
            .iter()
            .any(|e| e.source == "root" && e.target == "c1" && e.kind == EdgeKind::Containment));
        assert!(graph.edges.iter().any(|e| e.source == "f_scalar"
            && e.target == "e_call"
            && e.kind == EdgeKind::FieldValue));
        assert!(graph.edges.iter().any(|e| e.source == "e_call"
            && e.target == "c_arg"
            && e.kind == EdgeKind::Application));
        assert!(graph.edges.iter().any(|e| e.source == "list"
            && e.target == "el_container"
            && e.kind == EdgeKind::ListMembership));
        assert!(graph.edges.iter().any(|e| e.source == "list"
            && e.target == "el_str"
            && e.kind == EdgeKind::ListMembership));

        // Reference/scope links supplied by the model become scope edges.
        let mut linked = sample_model();
        linked.links.push(ProjectionLink {
            id: "link-scope".into(),
            source: "e_call".into(),
            target: "c_arg".into(),
            kind: "scope-reference".into(),
            view: "scope".into(),
            ..Default::default()
        });
        let graph = build_canvas_graph(&linked, &HashSet::new(), true);
        assert!(graph
            .edges
            .iter()
            .any(|edge| edge.kind == EdgeKind::ScopeReference
                && edge.source == "e_call"
                && edge.target == "c_arg"));
    }

    #[test]
    fn layout_is_deterministic_layered_and_contains_fields() {
        let model = sample_model();
        let first = build_canvas_graph(&model, &HashSet::new(), true);
        let second = build_canvas_graph(&model, &HashSet::new(), true);
        assert_eq!(first.nodes.len(), second.nodes.len());
        for (left, right) in first.nodes.iter().zip(second.nodes.iter()) {
            assert_eq!(left.id, right.id);
            assert_eq!(left.rect, right.rect);
            assert_eq!(left.fields.len(), right.fields.len());
        }
        let root = first.node("root").unwrap();
        let child = first.node("c1").unwrap();
        let call = first.node("e_call").unwrap();
        let arg = first.node("c_arg").unwrap();
        assert!(child.card_rect.x > root.card_rect.x);
        assert!(arg.card_rect.x > call.card_rect.x);
        assert!(root.rect.width > 0.0 && root.rect.height > 0.0);
        // fields sit inside their container panel
        for field in root.fields.iter().chain(child.fields.iter()) {
            assert!(field.rect.x >= root.card_rect.x.min(child.card_rect.x));
            assert!(field.rect.y > root.card_rect.y.min(child.card_rect.y));
        }
        let c1_field = first.field("f1").unwrap();
        assert!(c1_field.rect.x >= child.card_rect.x);
        assert!(c1_field.rect.right() <= child.card_rect.right());
        assert!(c1_field.rect.y >= child.card_rect.y);
        assert!(c1_field.rect.bottom() <= child.card_rect.bottom());
        // bounds contain every node
        for node in &first.nodes {
            assert!(node.rect.x >= first.bounds.x);
            assert!(node.rect.y >= first.bounds.y);
            assert!(node.rect.right() <= first.bounds.right());
            assert!(node.rect.bottom() <= first.bounds.bottom());
        }
        // nodes in the same column do not overlap vertically
        let mut columns: HashMap<i32, Vec<Rect>> = HashMap::new();
        for node in &first.nodes {
            columns
                .entry(node.card_rect.x.round() as i32)
                .or_default()
                .push(node.rect);
        }
        for rects in columns.values() {
            for (i, a) in rects.iter().enumerate() {
                for b in &rects[i + 1..] {
                    let overlap = a.y < b.bottom() && b.y < a.bottom();
                    assert!(!overlap, "nodes in the same column overlap: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn hit_testing_distinguishes_fields_headers_bodies_and_expressions() {
        let model = sample_model();
        let graph = build_canvas_graph(&model, &HashSet::new(), true);
        let root = graph.node("root").unwrap();
        let field = graph.field("f1").unwrap();
        let hit = graph
            .hit_test(field.rect.center_x(), field.rect.center_y())
            .unwrap();
        assert_eq!(hit.id, "f1");
        assert_eq!(hit.kind, CanvasHitKind::Field);
        let hit = graph
            .hit_test(root.header_rect.center_x(), root.header_rect.center_y())
            .unwrap();
        assert_eq!(hit.id, "root");
        assert_eq!(hit.kind, CanvasHitKind::ContainerHeader);
        let body_y = root.header_rect.bottom() + 4.0;
        let hit = graph.hit_test(root.card_rect.x + 3.0, body_y).unwrap();
        assert_eq!(hit.id, "root");
        assert_eq!(hit.kind, CanvasHitKind::ContainerBody);
        let call = graph.node("e_call").unwrap();
        let hit = graph
            .hit_test(call.card_rect.center_x(), call.card_rect.center_y())
            .unwrap();
        assert_eq!(hit.id, "e_call");
        assert_eq!(hit.kind, CanvasHitKind::Expression);
        assert!(graph.hit_test(-50.0, -50.0).is_none());
    }

    #[test]
    fn drop_target_mapping_finds_fields_and_container_headers_only() {
        let model = sample_model();
        let graph = build_canvas_graph(&model, &HashSet::new(), true);
        let field = graph.field("f_arg").unwrap();
        assert_eq!(
            graph.drop_target(field.rect.center_x(), field.rect.center_y()),
            Some(CanvasDropTarget::Field("f_arg".into()))
        );
        let root = graph.node("root").unwrap();
        assert_eq!(
            graph.drop_target(root.header_rect.center_x(), root.header_rect.center_y()),
            Some(CanvasDropTarget::ContainerHeader("root".into()))
        );
        let body_y = root.header_rect.bottom() + 4.0;
        assert_eq!(graph.drop_target(root.card_rect.x + 2.0, body_y), None);
        let call = graph.node("e_call").unwrap();
        assert_eq!(
            graph.drop_target(call.card_rect.center_x(), call.card_rect.center_y()),
            None
        );
    }

    #[test]
    fn collapse_hides_children_edges_and_expand_restores_them() {
        let model = sample_model();
        let mut collapsed = HashSet::new();
        assert!(toggle_container_collapsed(&mut collapsed, "c1"));
        let graph = build_canvas_graph(&model, &collapsed, true);
        let c1 = graph.node("c1").unwrap();
        assert!(c1.collapsed);
        assert!(c1.fields.is_empty());
        assert!(c1.hidden_count > 0);
        assert!(graph.nodes.iter().all(|node| node.id != "f1"));
        assert!(graph.edges.iter().all(|edge| edge.source != "f1"));
        // other branches remain visible
        assert!(graph.node("root").is_some());
        assert!(graph.field("f_scalar").is_some());
        assert!(!toggle_container_collapsed(&mut collapsed, "c1"));
        let graph = build_canvas_graph(&model, &collapsed, true);
        let c1 = graph.node("c1").unwrap();
        assert!(!c1.collapsed);
        assert_eq!(c1.fields.len(), 1);
        assert!(graph.field("f1").is_some());

        collapse_all(&model, &mut collapsed);
        assert!(!collapsed.contains("root"));
        assert!(collapsed.contains("c1"));
        assert!(collapsed.contains("c_arg"));
        assert!(collapsed.contains("el_container"));
        let graph = build_canvas_graph(&model, &collapsed, true);
        // root, c1 header, e_call, e_callee, c_arg header, list, el_str,
        // el_ident, el_container header
        assert_eq!(graph.nodes.len(), 9);
        assert!(graph.node("root").is_some());
        assert!(graph.node("c1").unwrap().collapsed);
        assert!(graph.node("c_arg").unwrap().collapsed);
        assert!(graph.node("el_container").unwrap().collapsed);
        assert!(graph.field("f1").is_none());
        assert!(graph.field("f_arg").is_none());
        assert!(graph.field("f_x").is_none());
        expand_all(&mut collapsed);
        let graph = build_canvas_graph(&model, &collapsed, true);
        assert!(graph.field("f1").is_some());
    }

    #[test]
    fn expression_filter_hides_leaf_expressions_but_keeps_structure() {
        let model = sample_model();
        let full = build_canvas_graph(&model, &HashSet::new(), true);
        let filtered = build_canvas_graph(&model, &HashSet::new(), false);
        assert!(full.node("e_callee").is_some());
        assert!(full.node("el_ident").is_some());
        assert!(filtered.node("e_callee").is_none());
        // structural nodes and containers remain
        assert!(filtered.node("e_call").is_some());
        assert!(filtered.node("c_arg").is_some());
        assert!(filtered.node("list").is_some());
        assert!(filtered.node("el_container").is_some());
        // list elements stay visible so list membership remains inspectable
        assert!(filtered.node("el_ident").is_some());
    }

    #[test]
    fn initial_transform_anchors_very_large_graphs_readably() {
        let bounds = Rect::new(0.0, 0.0, 5000.0, 3000.0);
        let fit = fit_transform(bounds, 1000.0, 700.0, 28.0);
        assert!(fit.zoom < 0.4);
        let initial = initial_transform(bounds, 1000.0, 700.0, 28.0);
        assert!(initial.zoom >= 0.5);
        let (sx, sy) = initial.world_to_screen(bounds.x, bounds.y);
        assert!(sx >= 20.0 && sy >= 20.0);
        let small = Rect::new(0.0, 0.0, 400.0, 300.0);
        assert_eq!(
            initial_transform(small, 1000.0, 700.0, 28.0),
            fit_transform(small, 1000.0, 700.0, 28.0)
        );
    }

    #[test]
    fn zoom_fit_and_transform_math() {
        let bounds = Rect::new(0.0, 0.0, 1000.0, 500.0);
        let fit = fit_transform(bounds, 600.0, 500.0, 40.0);
        assert!(fit.zoom <= MAX_FIT_ZOOM);
        assert!(fit.zoom >= MIN_ZOOM);
        let (sx, sy) = fit.world_to_screen(0.0, 0.0);
        let (ex, ey) = fit.world_to_screen(1000.0, 500.0);
        assert!(sx >= 0.0 && ex <= 600.0);
        assert!(sy >= 0.0 && ey <= 500.0);
        assert!((sx - (600.0 - ex)).abs() < 0.001);
        // world/screen roundtrip
        let world = fit.screen_to_world(sx, sy);
        assert!((world.0 - 0.0).abs() < 0.001);
        assert!((world.1 - 0.0).abs() < 0.001);
        // zoom around a point keeps that world point under the cursor
        let start = CanvasTransform::new(1.0, 10.0, 20.0);
        let before = start.screen_to_world(150.0, 90.0);
        let zoomed = start.zoom_around(1.5, 150.0, 90.0);
        let after = zoomed.screen_to_world(150.0, 90.0);
        assert!((before.0 - after.0).abs() < 0.001);
        assert!((before.1 - after.1).abs() < 0.001);
        assert!(zoomed.zoom > start.zoom);
        // clamping
        assert_eq!(zoom_by(10.0, 100.0), MAX_ZOOM);
        assert_eq!(zoom_by(1.0, 0.001), MIN_ZOOM);
        let small = fit_transform(Rect::new(0.0, 0.0, 100.0, 100.0), 1000.0, 800.0, 40.0);
        assert_eq!(small.zoom, MAX_FIT_ZOOM);
    }
}
