use nve_model::*;
use rnix::{Root, SyntaxKind, SyntaxKind::*, SyntaxNode, TextRange};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn content_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("fnv1a-{hash:016x}")
}

fn range_span(range: TextRange) -> Span {
    Span {
        start: u32::from(range.start()) as usize,
        end: u32::from(range.end()) as usize,
    }
}

fn is_expr_kind(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        NODE_APPLY
            | NODE_ASSERT
            | NODE_ATTR_SET
            | NODE_BIN_OP
            | NODE_CUR_POS
            | NODE_ERROR
            | NODE_HAS_ATTR
            | NODE_IDENT
            | NODE_IF_ELSE
            | NODE_LAMBDA
            | NODE_LEGACY_LET
            | NODE_LET_IN
            | NODE_LIST
            | NODE_LITERAL
            | NODE_PAREN
            | NODE_PATH_ABS
            | NODE_PATH_HOME
            | NODE_PATH_REL
            | NODE_PATH_SEARCH
            | NODE_SELECT
            | NODE_STRING
            | NODE_UNARY_OP
            | NODE_WITH
    )
}

fn expr_children(node: &SyntaxNode) -> Vec<SyntaxNode> {
    node.children()
        .filter(|child| is_expr_kind(child.kind()))
        .collect()
}

fn compact_text(text: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut last_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    let out = out.trim();
    if out.chars().count() <= limit {
        out.to_string()
    } else {
        let mut cut = out.chars().take(limit).collect::<String>();
        cut.push_str("...");
        cut
    }
}

fn decode_simple_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        if !inner.contains("${") {
            let mut out = String::new();
            let mut chars = inner.chars();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    match chars.next() {
                        Some('n') => out.push('\n'),
                        Some('r') => out.push('\r'),
                        Some('t') => out.push('\t'),
                        Some('"') => out.push('"'),
                        Some('\\') => out.push('\\'),
                        Some('$') => out.push('$'),
                        Some(other) => {
                            out.push('\\');
                            out.push(other);
                        }
                        None => out.push('\\'),
                    }
                } else {
                    out.push(ch);
                }
            }
            return out;
        }
    }
    trimmed.to_string()
}

fn attrpath_names(attrpath: &SyntaxNode) -> Vec<(String, bool)> {
    attrpath
        .children()
        .filter_map(|node| match node.kind() {
            NODE_IDENT => Some((node.text().to_string(), false)),
            NODE_STRING => Some((decode_simple_string(&node.text().to_string()), false)),
            NODE_DYNAMIC => Some((node.text().to_string(), true)),
            _ => None,
        })
        .collect()
}

fn expr_kind_name(node: &SyntaxNode) -> &'static str {
    match node.kind() {
        NODE_APPLY => "call",
        NODE_ASSERT => "assertion",
        NODE_ATTR_SET => "attrset",
        NODE_BIN_OP => "operator",
        NODE_CUR_POS => "reference",
        NODE_ERROR => "parse_error",
        NODE_HAS_ATTR => "has_attr",
        NODE_IDENT => match node.text().to_string().as_str() {
            "true" | "false" | "null" => "literal",
            _ => "reference",
        },
        NODE_IF_ELSE => "conditional",
        NODE_LAMBDA => "function",
        NODE_LEGACY_LET => "legacy_let",
        NODE_LET_IN => "let",
        NODE_LIST => "list",
        NODE_LITERAL => "literal",
        NODE_PAREN => "paren",
        NODE_PATH_ABS | NODE_PATH_HOME | NODE_PATH_REL | NODE_PATH_SEARCH => "path",
        NODE_SELECT => "selection",
        NODE_STRING => "string",
        NODE_UNARY_OP => "unary_operator",
        NODE_WITH => "with",
        _ => "opaque",
    }
}

fn classify_node(node: &SyntaxNode) -> (Option<String>, Option<String>) {
    match node.kind() {
        NODE_STRING => {
            let text = node.text().to_string();
            let trimmed = text.trim_start();
            let form = if trimmed.starts_with("''") {
                "indented_string"
            } else {
                "string"
            };
            (Some("string".into()), Some(form.into()))
        }
        NODE_LITERAL => {
            let kind = node
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find_map(|t| match t.kind() {
                    TOKEN_INTEGER => Some("int"),
                    TOKEN_FLOAT => Some("float"),
                    TOKEN_URI => Some("string"),
                    _ => None,
                });
            let value_kind = kind.unwrap_or("literal").to_string();
            let form = if value_kind == "string" {
                Some("uri_string".into())
            } else {
                None
            };
            (Some(value_kind), form)
        }
        NODE_PATH_ABS => (Some("path".into()), Some("absolute_path".into())),
        NODE_PATH_REL => (Some("path".into()), Some("relative_path".into())),
        NODE_PATH_HOME => (Some("path".into()), Some("home_path".into())),
        NODE_PATH_SEARCH => (Some("path".into()), Some("lookup_path".into())),
        NODE_IDENT => match node.text().to_string().as_str() {
            "true" | "false" => (Some("bool".into()), None),
            "null" => (Some("null".into()), None),
            _ => (Some("reference".into()), None),
        },
        NODE_ATTR_SET => (Some("attrset".into()), Some("attrset".into())),
        NODE_LIST => (Some("list".into()), Some("list".into())),
        NODE_LAMBDA => (Some("function".into()), Some("function".into())),
        NODE_APPLY => {
            let (callee, _) = collect_apply(node);
            if callee.kind() == NODE_IDENT && callee.text().to_string() == "import" {
                (Some("import".into()), Some("import".into()))
            } else {
                (Some("call".into()), Some("call".into()))
            }
        }
        NODE_SELECT => (Some("selection".into()), None),
        _ => (Some(expr_kind_name(node).into()), None),
    }
}

fn leading_comments(node: &SyntaxNode, source: &str) -> Vec<String> {
    let start = u32::from(node.text_range().start()) as usize;
    if start == 0 || start > source.len() {
        return Vec::new();
    }
    let before = &source[..start];
    let mut lines: Vec<&str> = before.lines().collect();
    if !before.ends_with('\n') {
        lines.pop();
    }
    let mut comments = Vec::new();
    for line in lines.iter().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if trimmed.starts_with('#') {
            comments.push(trimmed.to_string());
        } else {
            break;
        }
    }
    comments.reverse();
    comments
}

fn lambda_params(node: &SyntaxNode) -> Vec<String> {
    let mut params = Vec::new();
    for child in node.children() {
        if child.kind() == NODE_PATTERN {
            for entry in child.children().filter(|c| c.kind() == NODE_PAT_ENTRY) {
                if let Some(ident) = entry.children().find(|c| c.kind() == NODE_IDENT) {
                    params.push(ident.text().to_string());
                }
            }
            if child
                .children_with_tokens()
                .any(|e| e.kind() == TOKEN_ELLIPSIS)
            {
                params.push("...".into());
            }
        } else if child.kind() == NODE_IDENT_PARAM {
            if let Some(ident) = child.children().find(|c| c.kind() == NODE_IDENT) {
                params.push(ident.text().to_string());
            }
        }
    }
    params
}

fn collect_apply(node: &SyntaxNode) -> (SyntaxNode, Vec<SyntaxNode>) {
    let mut args = Vec::new();
    let mut current = node.clone();
    loop {
        if current.kind() != NODE_APPLY {
            break;
        }
        let children = expr_children(&current);
        if children.len() < 2 {
            break;
        }
        args.push(children[1].clone());
        current = children[0].clone();
    }
    args.reverse();
    (current, args)
}

fn syntax_path_string(node: &SyntaxNode) -> Option<String> {
    match node.kind() {
        NODE_PATH_ABS | NODE_PATH_REL | NODE_PATH_HOME | NODE_PATH_SEARCH => {
            Some(node.text().to_string())
        }
        _ => None,
    }
}

struct Builder<'a> {
    source: &'a str,
    nodes: Vec<ModelNode>,
    index: HashMap<String, usize>,
    seen: HashSet<String>,
    diagnostics: Vec<String>,
}

impl<'a> Builder<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            nodes: Vec::new(),
            index: HashMap::new(),
            seen: HashSet::new(),
            diagnostics: Vec::new(),
        }
    }

    fn unique_id(&mut self, parent: &str, segment: &str) -> String {
        let base = if parent.is_empty() {
            segment.to_string()
        } else {
            format!("{parent}/{segment}")
        };
        let mut candidate = base.clone();
        let mut counter = 1;
        while self.seen.contains(&candidate) {
            counter += 1;
            candidate = format!("{base}#{counter}");
        }
        self.seen.insert(candidate.clone());
        candidate
    }

    fn register(&mut self, node: ModelNode) -> String {
        let id = node.id.clone();
        self.seen.insert(id.clone());
        self.index.insert(id.clone(), self.nodes.len());
        self.nodes.push(node);
        id
    }

    fn append_child(&mut self, parent: &str, child: &str) {
        if let Some(idx) = self.index.get(parent).copied() {
            self.nodes[idx].children.push(child.to_string());
        }
    }

    fn ensure_virtual(
        &mut self,
        parent_id: &str,
        parent_path: &[String],
        segment: &str,
        dynamic: bool,
    ) -> String {
        let base = format!("{parent_id}/v:{segment}");
        if let Some(idx) = self.index.get(&base).copied() {
            if self.nodes[idx].kind == "virtual_container" {
                return self.nodes[idx].id.clone();
            }
        }
        let id = if self.seen.contains(&base) {
            self.unique_id(parent_id, &format!("v:{segment}"))
        } else {
            self.seen.insert(base.clone());
            base
        };
        let mut path = parent_path.to_vec();
        path.push(segment.to_string());
        let node = ModelNode {
            id: id.clone(),
            class: "container".into(),
            kind: "virtual_container".into(),
            label: segment.to_string(),
            name: Some(segment.to_string()),
            attr_path: path,
            parent: Some(parent_id.to_string()),
            role: Some(if dynamic { "virtual_dynamic" } else { "virtual" }.into()),
            span: Span { start: 0, end: 0 },
            key_span: None,
            value_span: None,
            is_leaf: None,
            editable: false,
            source_form: Some("virtual".into()),
            value_kind: Some("attrset".into()),
            value_text: None,
            params: None,
            comments: Vec::new(),
            diagnostics: Vec::new(),
            children: Vec::new(),
        };
        let node_id = self.register(node);
        self.append_child(parent_id, &node_id);
        node_id
    }

    fn build_attrset_container(
        &mut self,
        node: &SyntaxNode,
        parent: Option<&str>,
        path: Vec<String>,
        name: Option<String>,
        role: Option<String>,
        comments: Vec<String>,
    ) -> String {
        let id = self.unique_id(parent.unwrap_or(""), &format!("c:{}", name.clone().unwrap_or_else(|| "root".into())));
        let span = range_span(node.text_range());
        let label = name.clone().unwrap_or_else(|| "root".into());
        let container = ModelNode {
            id: id.clone(),
            class: "container".into(),
            kind: "literal_attrset".into(),
            label,
            name,
            attr_path: path.clone(),
            parent: parent.map(|p| p.to_string()),
            role,
            span,
            key_span: None,
            value_span: Some(span),
            is_leaf: None,
            editable: false,
            source_form: Some("attrset".into()),
            value_kind: Some("attrset".into()),
            value_text: None,
            params: None,
            comments,
            diagnostics: Vec::new(),
            children: Vec::new(),
        };
        self.register(container);
        if let Some(p) = parent {
            self.append_child(p, &id);
        }

        for child in node.children() {
            match child.kind() {
                NODE_ATTRPATH_VALUE => self.add_binding(&id, &path, &child),
                NODE_INHERIT => self.add_inherit_row(&id, &path, &child),
                _ => {}
            }
        }
        id
    }

    fn add_binding(&mut self, container_id: &str, container_path: &[String], binding: &SyntaxNode) {
        let Some(attrpath) = binding.children().find(|c| c.kind() == NODE_ATTRPATH) else {
            return;
        };
        let Some(value_node) = binding.children().find(|c| is_expr_kind(c.kind())) else {
            return;
        };
        let segments = attrpath_names(&attrpath);
        if segments.is_empty() {
            return;
        }
        let mut current_id = container_id.to_string();
        let mut current_path = container_path.to_vec();
        let final_index = segments.len() - 1;
        for (name, dynamic) in segments.iter().take(final_index) {
            let vid = self.ensure_virtual(&current_id, &current_path, name, *dynamic);
            current_path.push(name.clone());
            current_id = vid;
        }
        let (name, dynamic) = segments[final_index].clone();
        let mut full_path = current_path.clone();
        full_path.push(name.clone());
        if value_node.kind() == NODE_ATTR_SET {
            let comments = leading_comments(binding, self.source);
            self.build_attrset_container(
                &value_node,
                Some(&current_id),
                full_path,
                Some(name),
                Some("value".into()),
                comments,
            );
            return;
        }

        let row_id = self.unique_id(&current_id, &format!("f:{name}"));
        let value_span = range_span(value_node.text_range());
        let (value_kind, source_form) = classify_node(&value_node);
        let row = ModelNode {
            id: row_id.clone(),
            class: "field_row".into(),
            kind: if dynamic { "dynamic_field" } else { "field_row" }.into(),
            label: name.clone(),
            name: Some(name.clone()),
            attr_path: full_path.clone(),
            parent: Some(current_id.clone()),
            role: Some("member".into()),
            span: range_span(binding.text_range()),
            key_span: Some(range_span(attrpath.text_range())),
            value_span: Some(value_span),
            is_leaf: None,
            editable: !dynamic,
            source_form,
            value_kind,
            value_text: Some(value_node.text().to_string()),
            params: None,
            comments: leading_comments(binding, self.source),
            diagnostics: Vec::new(),
            children: Vec::new(),
        };
        self.register(row);
        self.append_child(&current_id, &row_id);
        self.build_expr(&value_node, Some(&row_id), Some("value"), full_path);
    }

    fn add_inherit_row(&mut self, container_id: &str, container_path: &[String], inherit: &SyntaxNode) {
        let label = compact_text(&inherit.text().to_string(), 120);
        let row_id = self.unique_id(container_id, "f:inherit");
        let mut path = container_path.to_vec();
        path.push("inherit".into());
        let row = ModelNode {
            id: row_id.clone(),
            class: "field_row".into(),
            kind: "inherit".into(),
            label,
            name: None,
            attr_path: path,
            parent: Some(container_id.to_string()),
            role: Some("member".into()),
            span: range_span(inherit.text_range()),
            key_span: Some(range_span(inherit.text_range())),
            value_span: None,
            is_leaf: None,
            editable: false,
            source_form: Some("inherit".into()),
            value_kind: Some("inherit".into()),
            value_text: Some(inherit.text().to_string()),
            params: None,
            comments: leading_comments(inherit, self.source),
            diagnostics: Vec::new(),
            children: Vec::new(),
        };
        self.register(row);
        self.append_child(container_id, &row_id);
    }

    fn build_expr(
        &mut self,
        node: &SyntaxNode,
        parent: Option<&str>,
        role: Option<&str>,
        path_prefix: Vec<String>,
    ) -> String {
        if node.kind() == NODE_ATTR_SET {
            let mut container_path = path_prefix;
            if let Some(r) = role {
                if r != "body" {
                    container_path.push(r.to_string());
                }
            }
            return self.build_attrset_container(
                node,
                parent,
                container_path,
                role.map(|r| r.to_string()),
                role.map(|r| r.to_string()),
                Vec::new(),
            );
        }

        let id = match parent {
            Some(p) => self.unique_id(p, role.unwrap_or("expr")),
            None => self.unique_id("", role.unwrap_or("root")),
        };
        let (value_kind, source_form) = classify_node(node);
        let params = if node.kind() == NODE_LAMBDA {
            Some(lambda_params(node))
        } else {
            None
        };
        let expression = ModelNode {
            id: id.clone(),
            class: "expression".into(),
            kind: expr_kind_name(node).into(),
            label: compact_text(&node.text().to_string(), 160),
            name: None,
            attr_path: path_prefix.clone(),
            parent: parent.map(|p| p.to_string()),
            role: role.map(|r| r.to_string()),
            span: range_span(node.text_range()),
            key_span: None,
            value_span: None,
            is_leaf: None,
            editable: false,
            source_form,
            value_kind,
            value_text: Some(node.text().to_string()),
            params,
            comments: Vec::new(),
            diagnostics: Vec::new(),
            children: Vec::new(),
        };
        self.register(expression);
        if let Some(p) = parent {
            self.append_child(p, &id);
        }

        match node.kind() {
            NODE_LAMBDA => {
                if let Some(body) = expr_children(node).into_iter().next() {
                    self.build_expr(&body, Some(&id), Some("body"), path_prefix);
                }
            }
            NODE_APPLY => {
                let (callee, args) = collect_apply(node);
                if callee.kind() == NODE_IDENT && callee.text().to_string() == "import" {
                    if let Some(idx) = self.index.get(&id).copied() {
                        self.nodes[idx].kind = "import".into();
                        self.nodes[idx].value_kind = Some("import".into());
                        self.nodes[idx].source_form = Some("import".into());
                    }
                    for (idx, arg) in args.iter().enumerate() {
                        let role = if args.len() == 1 {
                            "path".to_string()
                        } else {
                            format!("arg{}", idx)
                        };
                        self.build_expr(arg, Some(&id), Some(&role), path_prefix.clone());
                    }
                } else {
                    self.build_expr(&callee, Some(&id), Some("callee"), path_prefix.clone());
                    for (idx, arg) in args.iter().enumerate() {
                        self.build_expr(
                            arg,
                            Some(&id),
                            Some(&format!("arg{}", idx)),
                            path_prefix.clone(),
                        );
                    }
                }
            }
            NODE_SELECT => {
                let children = expr_children(node);
                if let Some(base) = children.first() {
                    self.build_expr(base, Some(&id), Some("base"), path_prefix.clone());
                }
                if let Some(default_expr) = children.get(1) {
                    self.build_expr(
                        default_expr,
                        Some(&id),
                        Some("default"),
                        path_prefix.clone(),
                    );
                }
            }
            NODE_LIST => {
                for (idx, item) in expr_children(node).iter().enumerate() {
                    self.build_expr(
                        item,
                        Some(&id),
                        Some(&format!("elem{}", idx)),
                        path_prefix.clone(),
                    );
                }
            }
            NODE_PAREN => {
                if let Some(inner) = expr_children(node).into_iter().next() {
                    self.build_expr(&inner, Some(&id), Some("inner"), path_prefix);
                }
            }
            NODE_IF_ELSE => {
                let children = expr_children(node);
                for (idx, role) in ["condition", "body", "else"].iter().enumerate() {
                    if let Some(child) = children.get(idx) {
                        self.build_expr(child, Some(&id), Some(role), path_prefix.clone());
                    }
                }
            }
            NODE_WITH => {
                let children = expr_children(node);
                if let Some(namespace) = children.first() {
                    self.build_expr(namespace, Some(&id), Some("namespace"), path_prefix.clone());
                }
                if let Some(body) = children.get(1) {
                    self.build_expr(body, Some(&id), Some("body"), path_prefix);
                }
            }
            NODE_ASSERT => {
                let children = expr_children(node);
                if let Some(condition) = children.first() {
                    self.build_expr(condition, Some(&id), Some("condition"), path_prefix.clone());
                }
                if let Some(body) = children.get(1) {
                    self.build_expr(body, Some(&id), Some("body"), path_prefix);
                }
            }
            NODE_BIN_OP => {
                let children = expr_children(node);
                if let Some(lhs) = children.first() {
                    self.build_expr(lhs, Some(&id), Some("lhs"), path_prefix.clone());
                }
                if let Some(rhs) = children.get(1) {
                    self.build_expr(rhs, Some(&id), Some("rhs"), path_prefix);
                }
            }
            NODE_UNARY_OP => {
                if let Some(inner) = expr_children(node).into_iter().next() {
                    self.build_expr(&inner, Some(&id), Some("inner"), path_prefix);
                }
            }
            NODE_HAS_ATTR => {
                if let Some(base) = expr_children(node).into_iter().next() {
                    self.build_expr(&base, Some(&id), Some("base"), path_prefix);
                }
            }
            _ => {
                for (idx, child) in expr_children(node).iter().enumerate() {
                    self.build_expr(
                        child,
                        Some(&id),
                        Some(&format!("child{}", idx)),
                        path_prefix.clone(),
                    );
                }
            }
        }
        id
    }

    fn finalize(&mut self) {
        for idx in (0..self.nodes.len()).rev() {
            if self.nodes[idx].class == "container" && self.nodes[idx].kind == "virtual_container" {
                let child_ids = self.nodes[idx].children.clone();
                if !child_ids.is_empty() {
                    let mut start = usize::MAX;
                    let mut end = 0;
                    for cid in child_ids {
                        if let Some(ci) = self.index.get(&cid).copied() {
                            start = start.min(self.nodes[ci].span.start);
                            end = end.max(self.nodes[ci].span.end);
                        }
                    }
                    if start != usize::MAX {
                        self.nodes[idx].span = Span { start, end };
                    }
                }
            }
        }
        for idx in 0..self.nodes.len() {
            if self.nodes[idx].class == "container" {
                let child_ids = self.nodes[idx].children.clone();
                let has_child_container = child_ids.iter().any(|cid| {
                    self.index
                        .get(cid)
                        .map(|ci| self.nodes[*ci].class == "container")
                        .unwrap_or(false)
                });
                self.nodes[idx].is_leaf = Some(!has_child_container);
            }
        }
    }
}

pub fn parse_document(file: &str, source: &str) -> DocumentModel {
    let parsed = Root::parse(source);
    let mut builder = Builder::new(source);
    let diagnostics: Vec<String> = parsed
        .errors()
        .iter()
        .map(|err| format!("{err}"))
        .collect();
    builder.diagnostics.extend(diagnostics.clone());
    let root_expr = parsed
        .syntax()
        .children()
        .find(|child| is_expr_kind(child.kind()));
    let root_id = match root_expr {
        Some(expr) if expr.kind() == NODE_ATTR_SET => builder.build_attrset_container(
            &expr,
            None,
            Vec::new(),
            None,
            None,
            Vec::new(),
        ),
        Some(expr) => builder.build_expr(&expr, None, Some("root"), Vec::new()),
        None => {
            let id = builder.unique_id("", "root");
            let node = ModelNode {
                id: id.clone(),
                class: "expression".into(),
                kind: "parse_error".into(),
                label: "parse error".into(),
                name: None,
                attr_path: Vec::new(),
                parent: None,
                role: None,
                span: Span { start: 0, end: source.len() },
                key_span: None,
                value_span: None,
                is_leaf: None,
                editable: false,
                source_form: None,
                value_kind: Some("error".into()),
                value_text: Some(source.to_string()),
                params: None,
                comments: Vec::new(),
                diagnostics: diagnostics.clone(),
                children: Vec::new(),
            };
            builder.register(node)
        }
    };
    builder.finalize();
    DocumentModel {
        file: file.to_string(),
        hash: content_hash(source),
        source: source.to_string(),
        root: root_id,
        nodes: builder.nodes,
        links: Vec::new(),
        diagnostics,
    }
}

pub fn model_file(workspace_root: &Path, rel: &str) -> Result<DocumentModel, String> {
    let path = safe_join(workspace_root, rel)?;
    let source = fs::read_to_string(&path).map_err(|e| format!("read {rel}: {e}"))?;
    Ok(parse_document(rel, &source))
}

fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err("absolute file path is not allowed".into());
    }
    for component in rel_path.components() {
        if matches!(component, Component::ParentDir | Component::RootDir | Component::Prefix(_)) {
            return Err("file path escapes workspace".into());
        }
    }
    Ok(root.join(rel_path))
}

fn collect_nix_files(root: &Path, current: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(current)
        .map_err(|e| format!("read_dir {}: {e}", current.display()))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), ".git" | "target" | "result" | ".direnv") || name.starts_with("result-") {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_nix_files(root, &path, out)?;
        } else if path.extension().map(|e| e == "nix").unwrap_or(false)
            || path.file_name().map(|n| n == "flake.lock").unwrap_or(false)
        {
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().to_string());
            }
        }
    }
    Ok(())
}

pub fn list_files(root: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    collect_nix_files(root, root, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_import_ranges(node: &SyntaxNode, ranges: &mut Vec<TextRange>) {
    if node.kind() == NODE_APPLY {
        let (callee, args) = collect_apply(node);
        if callee.kind() == NODE_IDENT && callee.text().to_string() == "import" {
            for arg in args {
                if syntax_path_string(&arg).is_some() {
                    ranges.push(arg.text_range());
                }
            }
        }
    }
    for child in node.children() {
        collect_import_ranges(&child, ranges);
    }
}

fn normalize_relative(from_file: &str, raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.starts_with('<') || value.starts_with('~') || value.starts_with('/') {
        return None;
    }
    let base = Path::new(from_file).parent().unwrap_or_else(|| Path::new(""));
    let joined = base.join(value);
    let mut components: Vec<String> = Vec::new();
    for component in joined.components() {
        match component {
            Component::Normal(part) => components.push(part.to_string_lossy().to_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                components.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if components.is_empty() {
        return None;
    }
    Some(components.join("/"))
}

pub fn file_overview(root: &Path) -> Result<FileOverview, String> {
    let files = list_files(root)?;
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for file in &files {
        let kind = if file == "flake.nix" {
            "flake"
        } else if file == "flake.lock" {
            "lock_file"
        } else {
            "file"
        };
        let label = Path::new(file)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| file.clone());
        nodes.push(OverviewNode {
            id: file.clone(),
            label,
            kind: kind.into(),
            path: file.clone(),
        });
    }
    let root_file = if files.iter().any(|f| f == "flake.nix") {
        "flake.nix".to_string()
    } else {
        files.first().cloned().unwrap_or_default()
    };
    for file in &files {
        if !file.ends_with(".nix") {
            continue;
        }
        let path = root.join(file);
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        let parsed = Root::parse(&source);
        let syntax = parsed.syntax();
        let mut import_ranges = Vec::new();
        collect_import_ranges(&syntax, &mut import_ranges);
        let mut seen = HashSet::new();
        for element in syntax.descendants_with_tokens() {
            let Some(token) = element.into_token() else {
                continue;
            };
            if !matches!(
                token.kind(),
                TOKEN_PATH_REL | TOKEN_PATH_ABS | TOKEN_PATH_HOME | TOKEN_PATH_SEARCH
            ) {
                continue;
            }
            let raw = token.text().to_string();
            if !raw.starts_with('.') {
                continue;
            }
            let Some(target) = normalize_relative(file, &raw) else {
                continue;
            };
            let key = (target.clone(), token.text_range());
            if !seen.insert(key) {
                continue;
            }
            let is_import = import_ranges.iter().any(|range| {
                range.start() <= token.text_range().start() && token.text_range().end() <= range.end()
            });
            let unresolved = !root.join(&target).exists();
            edges.push(OverviewEdge {
                source: file.clone(),
                target,
                kind: if is_import { "import" } else { "path_reference" }.into(),
                unresolved,
            });
        }
    }
    let mut known: HashSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
    let mut extra_nodes = Vec::new();
    for edge in &edges {
        if edge.unresolved || edge.target.is_empty() || known.contains(&edge.target) {
            continue;
        }
        let target_path = root.join(&edge.target);
        if target_path.is_file() {
            let label = Path::new(&edge.target)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| edge.target.clone());
            let kind = if edge.target == "flake.lock" {
                "lock_file"
            } else {
                "data_file"
            };
            extra_nodes.push(OverviewNode {
                id: edge.target.clone(),
                label,
                kind: kind.into(),
                path: edge.target.clone(),
            });
            known.insert(edge.target.clone());
        }
    }
    nodes.extend(extra_nodes);
    Ok(FileOverview {
        root: root_file,
        nodes,
        edges,
    })
}

pub fn lock_graph(root: &Path) -> Result<LockGraph, String> {
    let path = root.join("flake.lock");
    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(LockGraph {
                version: None,
                root: None,
                nodes: Vec::new(),
                edges: Vec::new(),
                diagnostics: vec!["flake.lock not found".into()],
            });
        }
        Err(err) => return Err(format!("read flake.lock: {err}")),
    };
    let mut diagnostics = Vec::new();
    let value: serde_json::Value = match serde_json::from_str(&source) {
        Ok(value) => value,
        Err(err) => {
            return Ok(LockGraph {
                version: None,
                root: None,
                nodes: Vec::new(),
                edges: Vec::new(),
                diagnostics: vec![format!("flake.lock parse error: {err}")],
            });
        }
    };
    let version = value.get("version").and_then(|v| v.as_u64());
    let root_label = value.get("root").and_then(|v| v.as_str()).map(|s| s.to_string());
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    if let Some(obj) = value.get("nodes").and_then(|v| v.as_object()) {
        let mut keys: Vec<String> = obj.keys().cloned().collect();
        keys.sort();
        for key in keys {
            let node_value = &obj[&key];
            let mut inputs = Vec::new();
            if let Some(inputs_obj) = node_value.get("inputs").and_then(|v| v.as_object()) {
                let mut input_names: Vec<String> = inputs_obj.keys().cloned().collect();
                input_names.sort();
                for input_name in input_names {
                    let target = inputs_obj[&input_name]
                        .as_str()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    inputs.push(input_name.clone());
                    edges.push(ModelLink {
                        id: format!("lock:{key}:{input_name}"),
                        kind: "lock_input".into(),
                        source: key.clone(),
                        target: target.clone(),
                        label: Some(input_name),
                    });
                }
            }
            nodes.push(LockNode {
                id: key.clone(),
                kind: "lock_node".into(),
                label: if Some(&key) == root_label.as_ref() {
                    format!("root ({key})")
                } else {
                    key
                },
                original: node_value.get("original").cloned(),
                locked: node_value.get("locked").cloned(),
                inputs,
            });
        }
    } else {
        diagnostics.push("flake.lock has no nodes object".into());
    }
    Ok(LockGraph {
        version,
        root: root_label,
        nodes,
        edges,
        diagnostics,
    })
}

fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| "file has no parent directory".to_string())?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let temp_name = format!(".{file_name}.nve-tmp-{}", std::process::id());
    let temp_path = parent.join(temp_name);
    fs::write(&temp_path, content).map_err(|e| format!("write temp file: {e}"))?;
    fs::rename(&temp_path, path).map_err(|e| format!("replace file: {e}"))
}

pub struct Workspace {
    root: PathBuf,
    undo: HashMap<String, Vec<String>>,
    redo: HashMap<String, Vec<String>>,
}

impl Workspace {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            undo: HashMap::new(),
            redo: HashMap::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn files(&self) -> Result<Vec<String>, String> {
        list_files(&self.root)
    }

    pub fn model(&self, rel: &str) -> Result<DocumentModel, String> {
        model_file(&self.root, rel)
    }

    pub fn overview(&self) -> Result<FileOverview, String> {
        file_overview(&self.root)
    }

    pub fn lock(&self) -> Result<LockGraph, String> {
        lock_graph(&self.root)
    }

    fn write_source(&mut self, rel: &str, new_source: String, base_source: Option<String>) -> Result<DocumentModel, String> {
        let path = safe_join(&self.root, rel)?;
        if let Some(base) = base_source {
            self.undo.entry(rel.to_string()).or_default().push(base);
            self.redo.entry(rel.to_string()).or_default().clear();
        }
        write_atomic(&path, &new_source)?;
        Ok(parse_document(rel, &new_source))
    }

    pub fn edit_field(
        &mut self,
        rel: &str,
        base_hash: &str,
        field_id: &str,
        replacement: &str,
    ) -> Result<DocumentModel, String> {
        let path = safe_join(&self.root, rel)?;
        let source = fs::read_to_string(&path).map_err(|e| format!("read {rel}: {e}"))?;
        let current_hash = content_hash(&source);
        if current_hash != base_hash {
            return Err("file changed on disk; reload before editing".into());
        }
        let model = parse_document(rel, &source);
        let node = model
            .nodes
            .iter()
            .find(|node| node.id == field_id)
            .ok_or_else(|| format!("field not found: {field_id}"))?;
        if !node.editable {
            return Err(format!("field is not editable: {field_id}"));
        }
        let span = node
            .value_span
            .ok_or_else(|| format!("field has no value span: {field_id}"))?;
        if span.start > span.end || span.end > source.len() {
            return Err("invalid value span".into());
        }
        let mut new_source = String::with_capacity(source.len() + replacement.len());
        new_source.push_str(&source[..span.start]);
        new_source.push_str(replacement);
        new_source.push_str(&source[span.end..]);
        self.write_source(rel, new_source, Some(source))
    }

    pub fn edit_raw(
        &mut self,
        rel: &str,
        base_hash: &str,
        new_source: &str,
    ) -> Result<DocumentModel, String> {
        let path = safe_join(&self.root, rel)?;
        let source = fs::read_to_string(&path).map_err(|e| format!("read {rel}: {e}"))?;
        if content_hash(&source) != base_hash {
            return Err("file changed on disk; reload before editing".into());
        }
        self.write_source(rel, new_source.to_string(), Some(source))
    }

    pub fn add_field(
        &mut self,
        rel: &str,
        base_hash: &str,
        container_id: &str,
        name: &str,
        value: &str,
    ) -> Result<DocumentModel, String> {
        let path = safe_join(&self.root, rel)?;
        let source = fs::read_to_string(&path).map_err(|e| format!("read {rel}: {e}"))?;
        if content_hash(&source) != base_hash {
            return Err("file changed on disk; reload before editing".into());
        }
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err("field name must be a non-empty identifier".into());
        }
        if value.trim().is_empty() {
            return Err("value expression must not be empty".into());
        }
        let model = parse_document(rel, &source);
        let container = model
            .nodes
            .iter()
            .find(|node| node.id == container_id)
            .ok_or_else(|| format!("container not found: {container_id}"))?;
        if container.class != "container" || container.kind != "literal_attrset" {
            return Err("fields can only be added to literal attrset containers".into());
        }
        let duplicate = model.nodes.iter().any(|node| {
            node.parent.as_deref() == Some(container_id) && node.name.as_deref() == Some(name)
        });
        if duplicate {
            return Err(format!("field already exists in container: {name}"));
        }
        let span = container.span;
        let slice = source
            .get(span.start..span.end)
            .ok_or_else(|| "invalid container span".to_string())?;
        let close_rel = slice.rfind('}').ok_or_else(|| "container has no closing brace".to_string())?;
        let close_abs = span.start + close_rel;
        let close_line_start = source[..close_abs].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let close_prefix = &source[close_line_start..close_abs];
        let (insert_at, insertion) = if close_prefix.trim().is_empty() {
            let field_indent = format!("{close_prefix}  ");
            (
                close_line_start,
                format!("{field_indent}{name} = {value};\n"),
            )
        } else {
            (close_abs, format!("\n  {name} = {value};\n"))
        };
        let mut new_source = String::with_capacity(source.len() + insertion.len());
        new_source.push_str(&source[..insert_at]);
        new_source.push_str(&insertion);
        new_source.push_str(&source[insert_at..]);
        self.write_source(rel, new_source, Some(source))
    }

    pub fn delete_field(
        &mut self,
        rel: &str,
        base_hash: &str,
        field_id: &str,
    ) -> Result<DocumentModel, String> {
        let path = safe_join(&self.root, rel)?;
        let source = fs::read_to_string(&path).map_err(|e| format!("read {rel}: {e}"))?;
        if content_hash(&source) != base_hash {
            return Err("file changed on disk; reload before editing".into());
        }
        let model = parse_document(rel, &source);
        let field = model
            .nodes
            .iter()
            .find(|node| node.id == field_id)
            .ok_or_else(|| format!("field not found: {field_id}"))?;
        if field.class != "field_row" {
            return Err("only field rows can be deleted through this operation".into());
        }
        if !field.editable {
            return Err("field is not editable".into());
        }
        let span = field.span;
        let line_start = source[..span.start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line_end = source[span.end..]
            .find('\n')
            .map(|i| span.end + i + 1)
            .unwrap_or(source.len());
        let before = &source[line_start..span.start];
        let after = &source[span.end..line_end];
        let (start, end) = if before.trim().is_empty() && after.trim().is_empty() {
            (line_start, line_end)
        } else {
            (span.start, span.end)
        };
        let mut new_source = String::with_capacity(source.len());
        new_source.push_str(&source[..start]);
        new_source.push_str(&source[end..]);
        self.write_source(rel, new_source, Some(source))
    }

    pub fn undo(&mut self, rel: &str) -> Result<DocumentModel, String> {
        let path = safe_join(&self.root, rel)?;
        let current = fs::read_to_string(&path).map_err(|e| format!("read {rel}: {e}"))?;
        let previous = self
            .undo
            .get_mut(rel)
            .and_then(|stack| stack.pop())
            .ok_or_else(|| "nothing to undo".to_string())?;
        self.redo.entry(rel.to_string()).or_default().push(current);
        write_atomic(&path, &previous)?;
        Ok(parse_document(rel, &previous))
    }

    pub fn redo(&mut self, rel: &str) -> Result<DocumentModel, String> {
        let path = safe_join(&self.root, rel)?;
        let current = fs::read_to_string(&path).map_err(|e| format!("read {rel}: {e}"))?;
        let next = self
            .redo
            .get_mut(rel)
            .and_then(|stack| stack.pop())
            .ok_or_else(|| "nothing to redo".to_string())?;
        self.undo.entry(rel.to_string()).or_default().push(current);
        write_atomic(&path, &next)?;
        Ok(parse_document(rel, &next))
    }
}

pub fn debug_tree(source: &str) -> String {
    format!("{:#?}", Root::parse(source).syntax())
}
