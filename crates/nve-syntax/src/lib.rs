use nve_model::{
    BindingInfo, Choice, DocumentModel, FactMeta, FieldDescriptor, ModelNode, ProjectionLink,
    ScopeInfo, Span, CLASS_CONTAINER, CLASS_EXPRESSION, CLASS_FIELD_ROW, KIND_LITERAL_ATTRSET,
    KIND_VIRTUAL_CONTAINER,
};
use rnix::ast;
use rnix::SyntaxKind;
use rowan::ast::AstNode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

pub fn content_hash(source: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(source.as_bytes());
    let digest = hasher.finalize();
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

pub fn line_start(source: &str, offset: usize) -> usize {
    let offset = floor_char_boundary(source, offset.min(source.len()));
    source[..offset]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0)
}

pub fn line_end(source: &str, offset: usize) -> usize {
    let offset = floor_char_boundary(source, offset.min(source.len()));
    source[offset..]
        .find('\n')
        .map(|index| offset + index)
        .unwrap_or(source.len())
}

pub fn indentation_at(source: &str, offset: usize) -> String {
    let offset = floor_char_boundary(source, offset.min(source.len()));
    let start = line_start(source, offset);
    let line = &source[start..offset];
    line.chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .collect()
}

fn floor_char_boundary(source: &str, mut offset: usize) -> usize {
    while offset > 0 && !source.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

pub fn leading_comment_block(source: &str, node_start: usize) -> Option<(Span, Vec<String>)> {
    let node_start = floor_char_boundary(source, node_start.min(source.len()));
    let node_line_start = line_start(source, node_start);
    if node_line_start == 0 {
        return None;
    }

    let comment_spans = comment_token_spans(source);
    let mut cursor_line_start = node_line_start;
    let mut block_start = node_line_start;
    let mut found = false;

    loop {
        let Some((start, end)) = previous_line_range(source, cursor_line_start) else {
            break;
        };
        match classify_line(source, start, end, &comment_spans) {
            LineClass::Comment => {
                block_start = start;
                cursor_line_start = start;
                found = true;
            }
            LineClass::Blank | LineClass::Code => break,
        }
        if cursor_line_start == 0 {
            break;
        }
    }

    if !found {
        return None;
    }

    let span = Span::new(block_start, node_line_start);
    let text = &source[block_start..node_line_start];
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| line.trim().to_string())
        .collect();
    if lines.last().map(|line| line.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    Some((span, lines))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineClass {
    Comment,
    Blank,
    Code,
}

fn comment_token_spans(source: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut offset = 0usize;
    for (kind, text) in rnix::tokenizer::tokenize(source) {
        let start = offset;
        offset += text.len();
        if kind == SyntaxKind::TOKEN_COMMENT {
            spans.push((start, offset));
        }
    }
    spans
}

fn previous_line_range(source: &str, current_line_start: usize) -> Option<(usize, usize)> {
    if current_line_start == 0 {
        return None;
    }
    if current_line_start > source.len() {
        return None;
    }
    let newline = current_line_start - 1;
    if source.as_bytes().get(newline) != Some(&b'\n') {
        // current_line_start might still be a valid line start only after a newline,
        // so scan back defensively for the previous line boundary.
        let mut search_end = current_line_start;
        while search_end > 0 && source.as_bytes().get(search_end - 1) != Some(&b'\n') {
            search_end -= 1;
        }
        if search_end == 0 {
            return None;
        }
    }
    let content_end = current_line_start.saturating_sub(1);
    let start = source[..content_end]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    Some((start, content_end))
}

fn classify_line(
    source: &str,
    line_start: usize,
    line_end: usize,
    comments: &[(usize, usize)],
) -> LineClass {
    let slice = &source[line_start..line_end];
    if slice.trim().is_empty() {
        let inside_comment = comments
            .iter()
            .any(|(start, end)| *start <= line_start && line_end <= *end);
        return if inside_comment {
            LineClass::Comment
        } else {
            LineClass::Blank
        };
    }

    let mut saw_comment = false;
    for (offset, ch) in slice.char_indices() {
        if ch.is_whitespace() {
            continue;
        }
        let absolute = line_start + offset;
        let in_comment = comments
            .iter()
            .any(|(start, end)| *start <= absolute && absolute < *end);
        if !in_comment {
            return LineClass::Code;
        }
        saw_comment = true;
    }
    if saw_comment {
        LineClass::Comment
    } else {
        LineClass::Blank
    }
}

pub fn parse_document(file: &str, source: &str) -> DocumentModel {
    let parse = rnix::Root::parse(source);
    let diagnostics: Vec<String> = parse
        .errors()
        .iter()
        .map(|error| error.to_string())
        .collect();
    let syntax = parse.syntax();
    let expr = ast::Root::cast(syntax).and_then(|root| root.expr());

    let mut builder = Builder::new(file, source);
    let root_scope = builder.create_scope(None, None, global_bindings(), false, None);

    match expr {
        Some(ast::Expr::AttrSet(attrset)) => {
            let span = node_span(attrset.syntax());
            builder.create_literal_container(
                &attrset,
                Vec::new(),
                None,
                span,
                None,
                Some(span),
                None,
                &root_scope,
                None,
                Some("root"),
            );
        }
        Some(other) => {
            builder.build_expr(&other, Vec::new(), &root_scope, None, None, Some("root"));
        }
        None => {
            let span = Span::new(0, source.len());
            let node = ModelNode {
                id: "root".to_string(),
                class: CLASS_EXPRESSION.to_string(),
                kind: "open".to_string(),
                span,
                scope_id: Some(root_scope),
                editable: false,
                descriptor: descriptor_for_kind("open"),
                meta: FactMeta::syntax(),
                ..Default::default()
            };
            builder.push_node(node, None, Some("root"));
        }
    }

    builder.finalize();

    DocumentModel {
        file: file.to_string(),
        hash: content_hash(source),
        source: source.to_string(),
        root: "root".to_string(),
        nodes: builder.nodes,
        diagnostics,
        scopes: builder.scopes,
        links: builder.links,
        schema_version: None,
    }
}

pub fn model_file(root: &Path, rel: &str) -> Result<DocumentModel, String> {
    let path = root.join(rel);
    let source = std::fs::read_to_string(&path).map_err(|err| format!("read {rel}: {err}"))?;
    Ok(parse_document(rel, &source))
}

fn global_bindings() -> Vec<BindingInfo> {
    const GLOBALS: &[&str] = &[
        "builtins",
        "import",
        "abort",
        "baseNameOf",
        "dirOf",
        "fetchTarball",
        "fetchGit",
        "fetchTree",
        "fromTOML",
        "isNull",
        "map",
        "placeholder",
        "removeAttrs",
        "throw",
        "toString",
        "true",
        "false",
        "null",
    ];
    GLOBALS
        .iter()
        .map(|name| BindingInfo {
            name: (*name).to_string(),
            kind: "global".to_string(),
            detail: None,
            span: None,
            source_form: None,
        })
        .collect()
}

#[derive(Clone, Debug)]
struct Segment {
    name: String,
    dynamic: bool,
}

fn node_span(node: &rnix::SyntaxNode) -> Span {
    let range = node.text_range();
    Span::new(usize::from(range.start()), usize::from(range.end()))
}

fn source_slice<'a>(source: &'a str, span: Span) -> &'a str {
    if span.start <= span.end
        && span.end <= source.len()
        && source.is_char_boundary(span.start)
        && source.is_char_boundary(span.end)
    {
        &source[span.start..span.end]
    } else {
        ""
    }
}

fn is_standalone_at(source: &str, offset: usize) -> bool {
    let offset = floor_char_boundary(source, offset.min(source.len()));
    let start = line_start(source, offset);
    source[start..offset].chars().all(char::is_whitespace)
}

fn decode_string_literal(raw: &str) -> Option<String> {
    let (inner, multiline) = if raw.starts_with("''") && raw.ends_with("''") && raw.len() >= 4 {
        (&raw[2..raw.len() - 2], true)
    } else if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        (&raw[1..raw.len() - 1], false)
    } else {
        return None;
    };

    let mut output = String::new();
    if multiline {
        let mut chars = inner.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    match chars.peek().copied() {
                        Some('\'') => {
                            chars.next();
                            output.push_str("''");
                        }
                        Some('$') => {
                            chars.next();
                            output.push('$');
                        }
                        Some('\\') => {
                            chars.next();
                            if let Some(next) = chars.next() {
                                match next {
                                    'n' => output.push('\n'),
                                    'r' => output.push('\r'),
                                    't' => output.push('\t'),
                                    other => output.push(other),
                                }
                            }
                        }
                        _ => output.push('\''),
                    }
                } else {
                    output.push('\'');
                }
            } else {
                output.push(ch);
            }
        }
    } else {
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                if let Some(next) = chars.next() {
                    match next {
                        'n' => output.push('\n'),
                        'r' => output.push('\r'),
                        't' => output.push('\t'),
                        other => output.push(other),
                    }
                }
            } else {
                output.push(ch);
            }
        }
    }
    Some(output)
}

fn attr_segment(attr: &ast::Attr, source: &str) -> Option<Segment> {
    match attr {
        ast::Attr::Ident(ident) => Some(Segment {
            name: source_slice(source, node_span(ident.syntax())).to_string(),
            dynamic: false,
        }),
        ast::Attr::Dynamic(dynamic) => Some(Segment {
            name: source_slice(source, node_span(dynamic.syntax())).to_string(),
            dynamic: true,
        }),
        ast::Attr::Str(string) => {
            let span = node_span(string.syntax());
            let raw = source_slice(source, span);
            let has_interpolation = string
                .syntax()
                .children()
                .any(|child| child.kind() == SyntaxKind::NODE_INTERPOL);
            if has_interpolation {
                Some(Segment {
                    name: raw.to_string(),
                    dynamic: true,
                })
            } else {
                Some(Segment {
                    name: decode_string_literal(raw).unwrap_or_else(|| raw.to_string()),
                    dynamic: false,
                })
            }
        }
    }
}

fn attrpath_segments(attrpath: &ast::Attrpath, source: &str) -> Vec<Segment> {
    attrpath
        .attrs()
        .filter_map(|attr| attr_segment(&attr, source))
        .collect()
}

fn descriptor_for_kind(kind: &str) -> FieldDescriptor {
    let mut descriptor = FieldDescriptor::default();
    match kind {
        "bool" => {
            descriptor.value_kind = Some("bool".to_string());
            descriptor.source_form = Some("literal_bool".to_string());
            descriptor.selection_policy = Some("closed_enum".to_string());
            descriptor.choices = vec![Choice::new("true", "true"), Choice::new("false", "false")];
        }
        "int" => {
            descriptor.value_kind = Some("int".to_string());
            descriptor.source_form = Some("literal_number".to_string());
            descriptor.selection_policy = Some("raw_text".to_string());
            descriptor.raw_fallback = true;
        }
        "float" => {
            descriptor.value_kind = Some("float".to_string());
            descriptor.source_form = Some("literal_number".to_string());
            descriptor.selection_policy = Some("raw_text".to_string());
            descriptor.raw_fallback = true;
        }
        "string" => {
            descriptor.value_kind = Some("string".to_string());
            descriptor.source_form = Some("quoted_string".to_string());
            descriptor.selection_policy = Some("raw_text".to_string());
            descriptor.raw_fallback = true;
        }
        "path" => {
            descriptor.value_kind = Some("nixPath".to_string());
            descriptor.source_form = Some("nix_path".to_string());
            descriptor.selection_policy = Some("file_picker".to_string());
            descriptor.raw_fallback = true;
        }
        "list" => {
            descriptor.value_kind = Some("list".to_string());
            descriptor.source_form = Some("list_literal".to_string());
            descriptor.structural_role = Some("list_field".to_string());
            descriptor.selection_policy = Some("raw_expression".to_string());
            descriptor.ordering = Some("ordered".to_string());
            descriptor.raw_fallback = true;
        }
        "function" => {
            descriptor.value_kind = Some("function".to_string());
            descriptor.source_form = Some("expression".to_string());
            descriptor.selection_policy = Some("raw_expression".to_string());
            descriptor.raw_fallback = true;
        }
        _ => {
            descriptor.value_kind = Some("expression".to_string());
            descriptor.source_form = Some("expression".to_string());
            descriptor.selection_policy = Some("raw_expression".to_string());
            descriptor.raw_fallback = true;
        }
    }
    descriptor
}

fn string_is_indented(string: &ast::Str, source: &str) -> bool {
    source_slice(source, node_span(string.syntax())).starts_with("''")
}

fn expr_descriptor(
    expr: &ast::Expr,
    source: &str,
    attr_path: Option<&[String]>,
    field_name: Option<&str>,
) -> FieldDescriptor {
    let mut descriptor = match expr {
        ast::Expr::Ident(ident) => {
            let text = source_slice(source, node_span(ident.syntax()));
            if text == "true" || text == "false" {
                descriptor_for_kind("bool")
            } else {
                descriptor_for_kind("ident")
            }
        }
        ast::Expr::Literal(literal) => {
            let first_kind = literal
                .syntax()
                .children_with_tokens()
                .filter_map(|element| element.into_token())
                .next()
                .map(|token| token.kind());
            match first_kind {
                Some(SyntaxKind::TOKEN_INTEGER) => descriptor_for_kind("int"),
                Some(SyntaxKind::TOKEN_FLOAT) => descriptor_for_kind("float"),
                Some(SyntaxKind::TOKEN_URI) => descriptor_for_kind("uri"),
                _ => descriptor_for_kind("open"),
            }
        }
        ast::Expr::Str(string) => {
            let mut desc = descriptor_for_kind("string");
            desc.source_form = Some(if string_is_indented(string, source) {
                "indented_string".to_string()
            } else {
                "quoted_string".to_string()
            });
            desc
        }
        ast::Expr::Path(_) => descriptor_for_kind("path"),
        ast::Expr::List(_) => descriptor_for_kind("list"),
        ast::Expr::Lambda(_) => descriptor_for_kind("function"),
        ast::Expr::AttrSet(_) => {
            let mut desc = FieldDescriptor::default();
            desc.value_kind = Some("attrset".to_string());
            desc.source_form = Some("attrset_container".to_string());
            desc
        }
        _ => descriptor_for_kind("expression"),
    };

    if let Some(name) = field_name {
        if name == "type"
            && attr_path
                .map(|path| path.iter().any(|segment| segment == "apps"))
                .unwrap_or(false)
        {
            descriptor.value_kind = Some("enum".to_string());
            descriptor.source_form = Some("quoted_string".to_string());
            descriptor.selection_policy = Some("closed_enum".to_string());
            descriptor.choices = vec![Choice::new("app", "app")];
            descriptor.raw_fallback = false;
        }
        if name == "rev" || name == "narHash" {
            descriptor.value_kind = Some("hash".to_string());
        }
        if name == "description" {
            descriptor.value_kind = Some("string".to_string());
            descriptor.selection_policy = Some("raw_text".to_string());
            descriptor.raw_fallback = true;
        }
    }

    descriptor
}

fn literal_import_target(expr: &ast::Expr, source: &str) -> Option<String> {
    match expr {
        ast::Expr::Path(path) => {
            if path
                .syntax()
                .children()
                .any(|child| child.kind() == SyntaxKind::NODE_INTERPOL)
            {
                return None;
            }
            let text = source_slice(source, node_span(path.syntax())).to_string();
            if text.starts_with('<') {
                None
            } else {
                Some(text)
            }
        }
        ast::Expr::Str(string) => {
            if string
                .syntax()
                .children()
                .any(|child| child.kind() == SyntaxKind::NODE_INTERPOL)
            {
                return None;
            }
            decode_string_literal(source_slice(source, node_span(string.syntax())))
        }
        _ => None,
    }
}

fn resolve_import_target(file: &str, target: &str) -> String {
    let target_path = Path::new(target);
    let joined = if target_path.is_absolute() {
        PathBuf::from(target)
    } else {
        let base = Path::new(file).parent().unwrap_or_else(|| Path::new(""));
        base.join(target)
    };
    let mut parts: Vec<String> = Vec::new();
    let mut absolute = false;
    for component in joined.components() {
        match component {
            Component::Prefix(_) => {}
            Component::RootDir => absolute = true,
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(last) = parts.last() {
                    if last != ".." {
                        parts.pop();
                    } else {
                        parts.push("..".to_string());
                    }
                } else if !absolute {
                    parts.push("..".to_string());
                }
            }
            Component::Normal(part) => parts.push(part.to_string_lossy().to_string()),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_string()
    } else {
        joined
    }
}

fn tail_attrset(expr: &ast::Expr) -> Option<ast::AttrSet> {
    match expr {
        ast::Expr::AttrSet(attrset) => Some(attrset.clone()),
        ast::Expr::LetIn(let_in) => let_in.body().and_then(|body| tail_attrset(&body)),
        ast::Expr::With(with) => with.body().and_then(|body| tail_attrset(&body)),
        ast::Expr::Assert(assert) => assert.body().and_then(|body| tail_attrset(&body)),
        ast::Expr::Paren(paren) => paren.expr().and_then(|inner| tail_attrset(&inner)),
        _ => None,
    }
}

fn attrset_has_module_fields(attrset: &ast::AttrSet, source: &str) -> bool {
    for entry in attrset.syntax().children().filter_map(ast::Entry::cast) {
        match entry {
            ast::Entry::AttrpathValue(value) => {
                if let Some(attrpath) = value.attrpath() {
                    if let Some(first) = attrpath_segments(&attrpath, source).first() {
                        if !first.dynamic && (first.name == "options" || first.name == "config") {
                            return true;
                        }
                    }
                }
            }
            ast::Entry::Inherit(inherit) => {
                for attr in inherit.attrs() {
                    if let Some(segment) = attr_segment(&attr, source) {
                        if !segment.dynamic
                            && (segment.name == "options" || segment.name == "config")
                        {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

fn is_module_lambda(lambda: &ast::Lambda, source: &str) -> bool {
    lambda
        .body()
        .and_then(|body| tail_attrset(&body))
        .map(|attrset| attrset_has_module_fields(&attrset, source))
        .unwrap_or(false)
}

#[derive(Default)]
struct LambdaParams {
    names: Vec<String>,
    bindings: Vec<(String, Span, bool, &'static str)>,
    defaults: Vec<ast::Expr>,
    open: bool,
}

fn extract_lambda_params(lambda: &ast::Lambda, source: &str) -> LambdaParams {
    let mut result = LambdaParams::default();
    match lambda.param() {
        Some(ast::Param::Pattern(pattern)) => {
            result.open = pattern.ellipsis_token().is_some();
            if let Some(bind) = pattern.pat_bind().and_then(|bind| bind.ident()) {
                let name = source_slice(source, node_span(bind.syntax())).to_string();
                if !name.is_empty() {
                    result.names.push(name.clone());
                    result
                        .bindings
                        .push((name, node_span(bind.syntax()), false, "set_pattern"));
                }
            }
            for entry in pattern.pat_entries() {
                if let Some(ident) = entry.ident() {
                    let name = source_slice(source, node_span(ident.syntax())).to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let default = entry.default();
                    let has_default = default.is_some();
                    if let Some(default_expr) = default {
                        result.defaults.push(default_expr);
                    }
                    result.names.push(name.clone());
                    result.bindings.push((
                        name,
                        node_span(ident.syntax()),
                        has_default,
                        "set_pattern",
                    ));
                }
            }
            if result.open {
                result.names.push("...".to_string());
            }
        }
        Some(ast::Param::IdentParam(ident_param)) => {
            if let Some(ident) = ident_param.ident() {
                let name = source_slice(source, node_span(ident.syntax())).to_string();
                if !name.is_empty() {
                    result.names.push(name.clone());
                    result
                        .bindings
                        .push((name, node_span(ident.syntax()), false, "ident_param"));
                }
            }
        }
        None => {}
    }
    result
}

fn attrset_entries(attrset: &ast::AttrSet) -> Vec<ast::Entry> {
    attrset
        .syntax()
        .children()
        .filter_map(ast::Entry::cast)
        .collect()
}

fn entry_scope_bindings(entries: &[ast::Entry], kind: &str, source: &str) -> Vec<BindingInfo> {
    let mut seen = HashSet::new();
    let mut bindings = Vec::new();
    for entry in entries {
        match entry {
            ast::Entry::AttrpathValue(value) => {
                if let Some(attrpath) = value.attrpath() {
                    if let Some(first) = attrpath_segments(&attrpath, source).first() {
                        if !first.dynamic && seen.insert(first.name.clone()) {
                            bindings.push(BindingInfo {
                                name: first.name.clone(),
                                kind: kind.to_string(),
                                detail: None,
                                span: Some(node_span(value.syntax())),
                                source_form: None,
                            });
                        }
                    }
                }
            }
            ast::Entry::Inherit(inherit) => {
                for attr in inherit.attrs() {
                    if let Some(segment) = attr_segment(&attr, source) {
                        if !segment.dynamic && seen.insert(segment.name.clone()) {
                            bindings.push(BindingInfo {
                                name: segment.name.clone(),
                                kind: kind.to_string(),
                                detail: None,
                                span: Some(node_span(attr.syntax())),
                                source_form: None,
                            });
                        }
                    }
                }
            }
        }
    }
    bindings
}

struct Builder<'a> {
    file: &'a str,
    source: &'a str,
    nodes: Vec<ModelNode>,
    used_ids: HashSet<String>,
    scopes: Vec<ScopeInfo>,
    links: Vec<ProjectionLink>,
    link_ids: HashSet<String>,
    next_scope: usize,
    virtuals: HashMap<(String, Vec<String>), String>,
}

impl<'a> Builder<'a> {
    fn new(file: &'a str, source: &'a str) -> Self {
        Self {
            file,
            source,
            nodes: Vec::new(),
            used_ids: HashSet::new(),
            scopes: Vec::new(),
            links: Vec::new(),
            link_ids: HashSet::new(),
            next_scope: 0,
            virtuals: HashMap::new(),
        }
    }

    fn create_scope(
        &mut self,
        owner: Option<String>,
        parent: Option<String>,
        bindings: Vec<BindingInfo>,
        open: bool,
        detail: Option<String>,
    ) -> String {
        let id = format!("s{}", self.next_scope);
        self.next_scope += 1;
        self.scopes.push(ScopeInfo {
            id: id.clone(),
            owner,
            parent,
            bindings,
            open,
            detail,
        });
        id
    }

    fn alloc_id(&mut self, base: &str, span_start: usize) -> String {
        if !self.used_ids.contains(base) {
            self.used_ids.insert(base.to_string());
            return base.to_string();
        }
        let first = format!("{base}@{span_start}");
        if !self.used_ids.contains(&first) {
            self.used_ids.insert(first.clone());
            return first;
        }
        let mut index = 2usize;
        loop {
            let candidate = format!("{base}@{span_start}:{index}");
            if !self.used_ids.contains(&candidate) {
                self.used_ids.insert(candidate.clone());
                return candidate;
            }
            index += 1;
        }
    }

    fn push_node(
        &mut self,
        mut node: ModelNode,
        parent: Option<&str>,
        forced_id: Option<&str>,
    ) -> String {
        let id = if let Some(forced) = forced_id {
            self.used_ids.insert(forced.to_string());
            node.id = forced.to_string();
            forced.to_string()
        } else {
            let base = node.id.clone();
            let id = self.alloc_id(&base, node.span.start);
            node.id = id.clone();
            id
        };
        node.parent = parent.map(|value| value.to_string());
        self.nodes.push(node);
        if let Some(parent_id) = parent {
            if let Some(parent_node) = self
                .nodes
                .iter_mut()
                .find(|candidate| candidate.id == parent_id)
            {
                parent_node.children.push(id.clone());
            }
        }
        id
    }

    fn node_mut(&mut self, id: &str) -> Option<&mut ModelNode> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    fn attach_comments(&mut self, id: &str, at_start: usize) {
        let line = line_start(self.source, at_start);
        let anchor = Span::new(line, line);
        let block = leading_comment_block(self.source, at_start);
        if let Some(node) = self.node_mut(id) {
            node.comment_anchor = Some(anchor);
            node.descriptor.comment_anchor = Some(anchor);
            if let Some((span, comments)) = block {
                node.comments = comments;
                node.comment_block_span = Some(span);
            }
        }
    }

    fn set_comment_anchor(&mut self, id: &str, at_start: usize) {
        let line = line_start(self.source, at_start);
        let anchor = Span::new(line, line);
        if let Some(node) = self.node_mut(id) {
            node.comment_anchor = Some(anchor);
            node.descriptor.comment_anchor = Some(anchor);
        }
    }

    fn maybe_attach_standalone_comments(&mut self, id: &str, span_start: usize) {
        if is_standalone_at(self.source, span_start) {
            self.attach_comments(id, span_start);
        }
    }

    fn extend_span(&mut self, id: &str, span: Span) {
        if let Some(node) = self.node_mut(id) {
            node.span = node.span.union(span);
        }
    }

    fn push_expression(
        &mut self,
        node: ModelNode,
        parent: Option<&str>,
        forced_id: Option<&str>,
    ) -> String {
        let start = node.span.start;
        let id = self.push_node(node, parent, forced_id);
        self.maybe_attach_standalone_comments(&id, start);
        id
    }

    fn create_literal_container(
        &mut self,
        attrset: &ast::AttrSet,
        attr_path: Vec<String>,
        name: Option<String>,
        span: Span,
        key_span: Option<Span>,
        value_span: Option<Span>,
        parent: Option<&str>,
        enclosing_scope: &str,
        comments_start: Option<usize>,
        forced_id: Option<&str>,
    ) -> String {
        let base_id = match forced_id {
            Some(id) => id.to_string(),
            None => format!("c:{}", attr_path.join(".")),
        };
        let node = ModelNode {
            id: base_id,
            class: CLASS_CONTAINER.to_string(),
            kind: KIND_LITERAL_ATTRSET.to_string(),
            name,
            attr_path: attr_path.clone(),
            span,
            key_span,
            value_span,
            editable: true,
            scope_id: Some(enclosing_scope.to_string()),
            descriptor: FieldDescriptor {
                value_kind: Some("attrset".to_string()),
                source_form: Some("attrset_container".to_string()),
                ..Default::default()
            },
            meta: FactMeta::syntax(),
            ..Default::default()
        };
        let container_id = self.push_node(node, parent, forced_id);
        if let Some(offset) = comments_start {
            self.attach_comments(&container_id, offset);
        }

        let entries = attrset_entries(attrset);
        let active_scope = if attrset.rec_token().is_some() {
            let bindings = entry_scope_bindings(&entries, "rec", self.source);
            self.create_scope(
                Some(container_id.clone()),
                Some(enclosing_scope.to_string()),
                bindings,
                false,
                None,
            )
        } else {
            enclosing_scope.to_string()
        };

        for entry in entries {
            self.process_entry(entry, &container_id, &attr_path, &active_scope);
        }
        container_id
    }

    fn ensure_virtual_chain(
        &mut self,
        parent_container_id: &str,
        parent_path: &[String],
        prefixes: &[Segment],
        binding_span: Span,
        scope_id: &str,
    ) -> String {
        let mut current_parent = parent_container_id.to_string();
        let mut current_path = parent_path.to_vec();
        for segment in prefixes {
            current_path.push(segment.name.clone());
            let key = (current_parent.clone(), current_path.clone());
            if let Some(existing) = self.virtuals.get(&key).cloned() {
                self.extend_span(&existing, binding_span);
                current_parent = existing;
                continue;
            }
            let node = ModelNode {
                id: format!("v:{}", current_path.join(".")),
                class: CLASS_CONTAINER.to_string(),
                kind: KIND_VIRTUAL_CONTAINER.to_string(),
                name: current_path.last().cloned(),
                attr_path: current_path.clone(),
                span: binding_span,
                editable: false,
                scope_id: Some(scope_id.to_string()),
                descriptor: FieldDescriptor {
                    value_kind: Some("attrset".to_string()),
                    read_only: true,
                    ..Default::default()
                },
                meta: FactMeta::syntax(),
                ..Default::default()
            };
            let virtual_id = self.push_node(node, Some(&current_parent), None);
            self.virtuals.insert(key, virtual_id.clone());
            current_parent = virtual_id;
        }
        current_parent
    }

    fn process_entry(
        &mut self,
        entry: ast::Entry,
        parent_container_id: &str,
        parent_path: &[String],
        scope_id: &str,
    ) {
        match entry {
            ast::Entry::AttrpathValue(value) => {
                let Some(attrpath) = value.attrpath() else {
                    return;
                };
                let segments = attrpath_segments(&attrpath, self.source);
                if segments.is_empty() {
                    return;
                }
                let Some(value_expr) = value.value() else {
                    return;
                };
                let binding_span = node_span(value.syntax());
                let binding_start = binding_span.start;
                let attrpath_span = node_span(attrpath.syntax());
                let value_span = node_span(value_expr.syntax());
                let mut full_path = parent_path.to_vec();
                full_path.extend(segments.iter().map(|segment| segment.name.clone()));
                let is_dynamic = segments.iter().any(|segment| segment.dynamic);
                let prefixes = &segments[..segments.len().saturating_sub(1)];
                let parent_id = self.ensure_virtual_chain(
                    parent_container_id,
                    parent_path,
                    prefixes,
                    binding_span,
                    scope_id,
                );

                if let ast::Expr::AttrSet(attrset) = &value_expr {
                    let name = segments.last().map(|segment| segment.name.clone());
                    let container_id = self.create_literal_container(
                        attrset,
                        full_path,
                        name,
                        value_span,
                        Some(attrpath_span),
                        Some(value_span),
                        Some(&parent_id),
                        scope_id,
                        Some(binding_start),
                        None,
                    );
                    if is_dynamic {
                        if let Some(node) = self.node_mut(&container_id) {
                            node.is_dynamic = true;
                            node.editable = false;
                            node.descriptor.read_only = true;
                        }
                    }
                } else {
                    let name = segments.last().map(|segment| segment.name.clone());
                    let mut descriptor = expr_descriptor(
                        &value_expr,
                        self.source,
                        Some(&full_path),
                        name.as_deref(),
                    );
                    descriptor.read_only = is_dynamic;
                    let node = ModelNode {
                        id: format!("f:{}", full_path.join(".")),
                        class: CLASS_FIELD_ROW.to_string(),
                        kind: "field_row".to_string(),
                        name,
                        attr_path: full_path.clone(),
                        span: binding_span,
                        key_span: Some(attrpath_span),
                        value_span: Some(value_span),
                        value_text: Some(source_slice(self.source, value_span).to_string()),
                        scope_id: Some(scope_id.to_string()),
                        editable: !is_dynamic,
                        is_dynamic,
                        descriptor,
                        meta: FactMeta::syntax(),
                        ..Default::default()
                    };
                    let row_id = self.push_node(node, Some(&parent_id), None);
                    self.attach_comments(&row_id, binding_start);
                    self.build_expr(&value_expr, full_path, scope_id, None, Some(&row_id), None);
                }
            }
            ast::Entry::Inherit(inherit) => {
                let inherit_span = node_span(inherit.syntax());
                let binding_start = inherit_span.start;
                let raw_text = source_slice(self.source, inherit_span).to_string();
                let from_expr = inherit.from().and_then(|from| from.expr());
                let attrs: Vec<ast::Attr> = inherit.attrs().collect();
                for (index, attr) in attrs.iter().enumerate() {
                    let Some(segment) = attr_segment(attr, self.source) else {
                        continue;
                    };
                    let attr_span = node_span(attr.syntax());
                    let mut full_path = parent_path.to_vec();
                    full_path.push(segment.name.clone());
                    let descriptor = FieldDescriptor {
                        value_kind: Some("expression".to_string()),
                        source_form: Some("inherit".to_string()),
                        selection_policy: Some("raw_text".to_string()),
                        read_only: true,
                        raw_fallback: true,
                        ..Default::default()
                    };
                    let node = ModelNode {
                        id: format!("f:{}", full_path.join(".")),
                        class: CLASS_FIELD_ROW.to_string(),
                        kind: "inherit_row".to_string(),
                        name: Some(segment.name.clone()),
                        attr_path: full_path.clone(),
                        span: inherit_span,
                        key_span: Some(attr_span),
                        value_span: Some(inherit_span),
                        value_text: Some(raw_text.clone()),
                        scope_id: Some(scope_id.to_string()),
                        editable: false,
                        is_dynamic: segment.dynamic,
                        descriptor,
                        meta: FactMeta::syntax(),
                        ..Default::default()
                    };
                    let row_id = self.push_node(node, Some(parent_container_id), None);
                    if index == 0 {
                        self.attach_comments(&row_id, binding_start);
                        if let Some(from) = &from_expr {
                            self.build_expr(
                                from,
                                parent_path.to_vec(),
                                scope_id,
                                None,
                                Some(&row_id),
                                None,
                            );
                        }
                    } else {
                        self.set_comment_anchor(&row_id, binding_start);
                    }
                }
            }
        }
    }

    fn build_expr(
        &mut self,
        expr: &ast::Expr,
        attr_path: Vec<String>,
        scope_id: &str,
        literal_name: Option<String>,
        parent: Option<&str>,
        forced_id: Option<&str>,
    ) -> Option<String> {
        let span = node_span(expr.syntax());
        match expr {
            ast::Expr::AttrSet(attrset) => {
                let name = literal_name.or_else(|| attr_path.last().cloned());
                let comments_start = if is_standalone_at(self.source, span.start) {
                    Some(span.start)
                } else {
                    None
                };
                Some(self.create_literal_container(
                    attrset,
                    attr_path,
                    name,
                    span,
                    None,
                    Some(span),
                    parent,
                    scope_id,
                    comments_start,
                    forced_id,
                ))
            }
            ast::Expr::Lambda(lambda) => {
                let params = extract_lambda_params(lambda, self.source);
                let module_form = is_module_lambda(lambda, self.source);
                let mut node =
                    base_expr_node("function", span, scope_id, descriptor_for_kind("function"));
                node.params = params.names.clone();
                if module_form {
                    node.tags.push("module_form".to_string());
                }
                let id = self.push_expression(node, parent, forced_id);
                let kind = if module_form {
                    "module_arg"
                } else {
                    "lambda_param"
                };
                let bindings: Vec<BindingInfo> = params
                    .bindings
                    .iter()
                    .map(|(name, span, has_default, source_form)| BindingInfo {
                        name: name.clone(),
                        kind: kind.to_string(),
                        detail: if *has_default {
                            Some("default".to_string())
                        } else {
                            None
                        },
                        span: Some(*span),
                        source_form: Some((*source_form).to_string()),
                    })
                    .collect();
                let param_scope = self.create_scope(
                    Some(id.clone()),
                    Some(scope_id.to_string()),
                    bindings,
                    params.open,
                    None,
                );
                for default_expr in &params.defaults {
                    self.build_expr(
                        default_expr,
                        attr_path.clone(),
                        &param_scope,
                        None,
                        Some(&id),
                        None,
                    );
                }
                if let Some(body) = lambda.body() {
                    self.build_expr(&body, attr_path, &param_scope, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::Apply(_) => {
                let mut args_rev: Vec<ast::Expr> = Vec::new();
                let mut cursor = expr.clone();
                let base: ast::Expr = loop {
                    match cursor {
                        ast::Expr::Apply(apply) => {
                            let argument = apply.argument();
                            let lhs = apply.lambda();
                            if let Some(argument) = argument {
                                args_rev.push(argument);
                            }
                            if let Some(lhs) = lhs {
                                cursor = lhs;
                            } else {
                                break ast::Expr::Apply(apply);
                            }
                        }
                        other => break other,
                    }
                };
                args_rev.reverse();
                let is_import = matches!(
                    &base,
                    ast::Expr::Ident(ident)
                        if source_slice(self.source, node_span(ident.syntax())) == "import"
                );
                let kind = if is_import { "import" } else { "call" };
                let callee = if is_import {
                    Some("import".to_string())
                } else {
                    Some(
                        source_slice(self.source, node_span(base.syntax()))
                            .trim()
                            .to_string(),
                    )
                };
                let mut node =
                    base_expr_node(kind, span, scope_id, descriptor_for_kind("expression"));
                node.callee = callee;
                let id = self.push_expression(node, parent, forced_id);

                self.build_expr(&base, attr_path.clone(), scope_id, None, Some(&id), None);
                for (index, argument) in args_rev.iter().enumerate() {
                    let mut arg_path = attr_path.clone();
                    let arg_name = format!("arg{index}");
                    let literal_name = if matches!(argument, ast::Expr::AttrSet(_)) {
                        arg_path.push(arg_name.clone());
                        Some(arg_name)
                    } else {
                        None
                    };
                    self.build_expr(argument, arg_path, scope_id, literal_name, Some(&id), None);
                }

                if is_import {
                    if let Some(first_arg) = args_rev.first() {
                        if let Some(target_literal) = literal_import_target(first_arg, self.source)
                        {
                            let target = resolve_import_target(self.file, &target_literal);
                            let link_id = format!("import:{}:{}", self.file, span.start);
                            if self.link_ids.insert(link_id.clone()) {
                                self.links.push(ProjectionLink {
                                    id: link_id,
                                    source: id.clone(),
                                    target,
                                    kind: "projects-to".to_string(),
                                    view: "file_overview".to_string(),
                                    source_anchors: vec![span],
                                    version_key: None,
                                    meta: FactMeta::syntax(),
                                });
                            }
                        }
                    }
                }
                Some(id)
            }
            ast::Expr::LetIn(let_in) => {
                let node = base_expr_node("let", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                let entries: Vec<ast::Entry> = let_in
                    .syntax()
                    .children()
                    .filter_map(ast::Entry::cast)
                    .collect();
                let bindings = entry_scope_bindings(&entries, "let", self.source);
                let let_scope = self.create_scope(
                    Some(id.clone()),
                    Some(scope_id.to_string()),
                    bindings,
                    false,
                    None,
                );
                for entry in entries {
                    match entry {
                        ast::Entry::AttrpathValue(value) => {
                            if let Some(value_expr) = value.value() {
                                self.build_expr(
                                    &value_expr,
                                    attr_path.clone(),
                                    &let_scope,
                                    None,
                                    Some(&id),
                                    None,
                                );
                            }
                        }
                        ast::Entry::Inherit(inherit) => {
                            if let Some(from) = inherit.from().and_then(|from| from.expr()) {
                                self.build_expr(
                                    &from,
                                    attr_path.clone(),
                                    &let_scope,
                                    None,
                                    Some(&id),
                                    None,
                                );
                            }
                        }
                    }
                }
                if let Some(body) = let_in.body() {
                    self.build_expr(&body, attr_path, &let_scope, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::LegacyLet(legacy) => {
                let node = base_expr_node("let", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                let entries: Vec<ast::Entry> = legacy
                    .syntax()
                    .children()
                    .filter_map(ast::Entry::cast)
                    .collect();
                let bindings = entry_scope_bindings(&entries, "let", self.source);
                let let_scope = self.create_scope(
                    Some(id.clone()),
                    Some(scope_id.to_string()),
                    bindings,
                    false,
                    None,
                );
                for entry in entries {
                    if let ast::Entry::AttrpathValue(value) = entry {
                        if let Some(value_expr) = value.value() {
                            self.build_expr(
                                &value_expr,
                                attr_path.clone(),
                                &let_scope,
                                None,
                                Some(&id),
                                None,
                            );
                        }
                    }
                }
                Some(id)
            }
            ast::Expr::With(with) => {
                let node =
                    base_expr_node("with", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                let namespace_text = with
                    .namespace()
                    .map(|namespace| {
                        source_slice(self.source, node_span(namespace.syntax()))
                            .trim()
                            .to_string()
                    })
                    .unwrap_or_default();
                let namespace_span = with
                    .namespace()
                    .map(|namespace| node_span(namespace.syntax()));
                let binding = BindingInfo {
                    name: "*".to_string(),
                    kind: "with".to_string(),
                    detail: Some(namespace_text.clone()),
                    span: namespace_span,
                    source_form: Some("expression".to_string()),
                };
                let with_scope = self.create_scope(
                    Some(id.clone()),
                    Some(scope_id.to_string()),
                    vec![binding],
                    true,
                    Some(namespace_text),
                );
                if let Some(namespace) = with.namespace() {
                    self.build_expr(
                        &namespace,
                        attr_path.clone(),
                        scope_id,
                        None,
                        Some(&id),
                        None,
                    );
                }
                if let Some(body) = with.body() {
                    self.build_expr(&body, attr_path, &with_scope, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::IfElse(if_else) => {
                let node = base_expr_node("if", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                if let Some(condition) = if_else.condition() {
                    self.build_expr(
                        &condition,
                        attr_path.clone(),
                        scope_id,
                        None,
                        Some(&id),
                        None,
                    );
                }
                if let Some(body) = if_else.body() {
                    self.build_expr(&body, attr_path.clone(), scope_id, None, Some(&id), None);
                }
                if let Some(else_body) = if_else.else_body() {
                    self.build_expr(&else_body, attr_path, scope_id, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::Assert(assert) => {
                let node =
                    base_expr_node("assert", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                if let Some(condition) = assert.condition() {
                    self.build_expr(
                        &condition,
                        attr_path.clone(),
                        scope_id,
                        None,
                        Some(&id),
                        None,
                    );
                }
                if let Some(body) = assert.body() {
                    self.build_expr(&body, attr_path, scope_id, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::BinOp(binop) => {
                let node =
                    base_expr_node("binop", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                if let Some(lhs) = binop.lhs() {
                    self.build_expr(&lhs, attr_path.clone(), scope_id, None, Some(&id), None);
                }
                if let Some(rhs) = binop.rhs() {
                    self.build_expr(&rhs, attr_path, scope_id, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::UnaryOp(unary) => {
                let node =
                    base_expr_node("unary", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                if let Some(inner) = unary.expr() {
                    self.build_expr(&inner, attr_path, scope_id, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::Paren(paren) => {
                let node =
                    base_expr_node("paren", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                if let Some(inner) = paren.expr() {
                    self.build_expr(&inner, attr_path, scope_id, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::List(list) => {
                let node = base_expr_node("list", span, scope_id, descriptor_for_kind("list"));
                let id = self.push_expression(node, parent, forced_id);
                let items: Vec<ast::Expr> = list.items().collect();
                for (index, item) in items.iter().enumerate() {
                    let mut item_path = attr_path.clone();
                    let item_name = format!("item{index}");
                    let literal_name = if matches!(item, ast::Expr::AttrSet(_)) {
                        item_path.push(item_name.clone());
                        Some(item_name)
                    } else {
                        None
                    };
                    self.build_expr(item, item_path, scope_id, literal_name, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::Str(string) => {
                let node = base_expr_node(
                    "string",
                    span,
                    scope_id,
                    expr_descriptor(expr, self.source, None, None),
                );
                let id = self.push_expression(node, parent, forced_id);
                self.build_interpolations(string.syntax(), &attr_path, scope_id, &id);
                Some(id)
            }
            ast::Expr::Path(path) => {
                let node = base_expr_node("path", span, scope_id, descriptor_for_kind("path"));
                let id = self.push_expression(node, parent, forced_id);
                self.build_interpolations(path.syntax(), &attr_path, scope_id, &id);
                Some(id)
            }
            ast::Expr::Ident(ident) => {
                let text = source_slice(self.source, node_span(ident.syntax()));
                let kind = if text == "true" || text == "false" {
                    "bool"
                } else {
                    "ident"
                };
                let node = base_expr_node(kind, span, scope_id, descriptor_for_kind(kind));
                Some(self.push_expression(node, parent, forced_id))
            }
            ast::Expr::Select(select) => {
                let node =
                    base_expr_node("select", span, scope_id, descriptor_for_kind("expression"));
                let id = self.push_expression(node, parent, forced_id);
                if let Some(base) = select.expr() {
                    self.build_expr(&base, attr_path.clone(), scope_id, None, Some(&id), None);
                }
                if let Some(attrpath) = select.attrpath() {
                    for attr in attrpath.attrs() {
                        match attr {
                            ast::Attr::Dynamic(dynamic) => {
                                if let Some(inner) = dynamic.expr() {
                                    self.build_expr(
                                        &inner,
                                        attr_path.clone(),
                                        scope_id,
                                        None,
                                        Some(&id),
                                        None,
                                    );
                                }
                            }
                            ast::Attr::Str(string) => {
                                self.build_interpolations(
                                    string.syntax(),
                                    &attr_path,
                                    scope_id,
                                    &id,
                                );
                            }
                            ast::Attr::Ident(_) => {}
                        }
                    }
                }
                Some(id)
            }
            ast::Expr::Literal(_literal) => {
                let first_kind = expr
                    .syntax()
                    .children_with_tokens()
                    .filter_map(|element| element.into_token())
                    .next()
                    .map(|token| token.kind());
                let kind = match first_kind {
                    Some(SyntaxKind::TOKEN_INTEGER) => "int",
                    Some(SyntaxKind::TOKEN_FLOAT) => "float",
                    Some(SyntaxKind::TOKEN_URI) => "uri",
                    _ => "open",
                };
                let node = base_expr_node(kind, span, scope_id, descriptor_for_kind(kind));
                Some(self.push_expression(node, parent, forced_id))
            }
            ast::Expr::HasAttr(has_attr) => {
                let node = base_expr_node("open", span, scope_id, descriptor_for_kind("open"));
                let id = self.push_expression(node, parent, forced_id);
                if let Some(inner) = has_attr.expr() {
                    self.build_expr(&inner, attr_path, scope_id, None, Some(&id), None);
                }
                Some(id)
            }
            ast::Expr::Error(_) => {
                let node =
                    base_expr_node("parse_error", span, scope_id, descriptor_for_kind("open"));
                Some(self.push_node(node, parent, forced_id))
            }
            ast::Expr::Root(root) => {
                if let Some(inner) = root.expr() {
                    self.build_expr(&inner, attr_path, scope_id, literal_name, parent, forced_id)
                } else {
                    let node = base_expr_node("open", span, scope_id, descriptor_for_kind("open"));
                    Some(self.push_expression(node, parent, forced_id))
                }
            }
        }
    }

    fn build_interpolations(
        &mut self,
        node: &rnix::SyntaxNode,
        attr_path: &[String],
        scope_id: &str,
        parent: &str,
    ) {
        let interpolations: Vec<ast::Interpol> = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::NODE_INTERPOL)
            .filter_map(ast::Interpol::cast)
            .collect();
        for interpolation in interpolations {
            if let Some(inner) = interpolation.expr() {
                self.build_expr(
                    &inner,
                    attr_path.to_vec(),
                    scope_id,
                    None,
                    Some(parent),
                    None,
                );
            }
        }
    }

    fn finalize(&mut self) {
        let container_ids: HashSet<String> = self
            .nodes
            .iter()
            .filter(|node| node.class == CLASS_CONTAINER)
            .map(|node| node.id.clone())
            .collect();
        let mut leaf_map: HashMap<String, bool> = HashMap::new();
        for node in &self.nodes {
            if node.class == CLASS_CONTAINER {
                let has_child_container = node
                    .children
                    .iter()
                    .any(|child| container_ids.contains(child));
                leaf_map.insert(node.id.clone(), !has_child_container);
            }
        }
        for node in &mut self.nodes {
            if node.class == CLASS_CONTAINER {
                node.is_leaf = Some(*leaf_map.get(&node.id).unwrap_or(&true));
                if node.id != "root" {
                    node.descriptor.structural_role = Some("child_container".to_string());
                }
            } else if node.class == CLASS_FIELD_ROW {
                if node.descriptor.value_kind.as_deref() == Some("list") {
                    node.descriptor.structural_role = Some("list_field".to_string());
                } else {
                    node.descriptor.structural_role = Some("leaf_field".to_string());
                }
            }
        }

        let root_is_literal_attrset = self.nodes.iter().any(|node| {
            node.id == "root" && node.class == CLASS_CONTAINER && node.kind == KIND_LITERAL_ATTRSET
        });
        if root_is_literal_attrset {
            let mut input_names: Vec<String> = Vec::new();
            for node in &self.nodes {
                if (node.class == CLASS_CONTAINER || node.class == CLASS_FIELD_ROW)
                    && node.attr_path.len() >= 2
                    && node.attr_path[0] == "inputs"
                {
                    let name = node.attr_path[1].clone();
                    if !input_names.contains(&name) {
                        input_names.push(name);
                    }
                }
            }
            if let Some(root) = self.nodes.iter_mut().find(|node| node.id == "root") {
                for name in input_names {
                    let tag = format!("flake_input:{name}");
                    if !root.tags.contains(&tag) {
                        root.tags.push(tag);
                    }
                }
            }
        }
    }
}

fn base_expr_node(
    kind: &str,
    span: Span,
    scope_id: &str,
    descriptor: FieldDescriptor,
) -> ModelNode {
    ModelNode {
        id: format!("e:{}:{}", span.start, span.end),
        class: CLASS_EXPRESSION.to_string(),
        kind: kind.to_string(),
        span,
        scope_id: Some(scope_id.to_string()),
        editable: true,
        descriptor,
        meta: FactMeta::syntax(),
        ..Default::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HighlightKind {
    Comment,
    String,
    StringEscape,
    Path,
    Uri,
    Number,
    Keyword,
    Constant,
    Identifier,
    Attribute,
    Operator,
    Punctuation,
    Interpolation,
    Whitespace,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightRange {
    pub start: usize,
    pub end: usize,
    pub kind: HighlightKind,
}

impl HighlightRange {
    pub fn new(start: usize, end: usize, kind: HighlightKind) -> Self {
        Self { start, end, kind }
    }
}

pub fn highlight_ranges(source: &str) -> Vec<HighlightRange> {
    let parse = rnix::Root::parse(source);
    let syntax = parse.syntax();
    let mut ranges = Vec::new();
    let mut frames: Vec<LexFrame> = Vec::new();
    for element in syntax.descendants_with_tokens() {
        if let Some(token) = element.into_token() {
            highlight_token(&token, source, &frames, &mut ranges);
            match token.kind() {
                SyntaxKind::TOKEN_STRING_START => frames.push(LexFrame::String {
                    multiline: token.text() == "''",
                }),
                SyntaxKind::TOKEN_STRING_END => {
                    if matches!(frames.last(), Some(LexFrame::String { .. })) {
                        frames.pop();
                    }
                }
                SyntaxKind::TOKEN_INTERPOL_START => frames.push(LexFrame::Interpol),
                SyntaxKind::TOKEN_INTERPOL_END => {
                    if matches!(frames.last(), Some(LexFrame::Interpol)) {
                        frames.pop();
                    }
                }
                _ => {}
            }
        }
    }
    normalize_ranges(ranges, source)
}

enum LexFrame {
    String { multiline: bool },
    Interpol,
}

fn normalize_ranges(mut ranges: Vec<HighlightRange>, source: &str) -> Vec<HighlightRange> {
    ranges.retain(|range| {
        range.start < range.end
            && range.end <= source.len()
            && source.is_char_boundary(range.start)
            && source.is_char_boundary(range.end)
    });
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut normalized: Vec<HighlightRange> = Vec::with_capacity(ranges.len());
    let mut cursor = 0usize;
    for range in ranges {
        let start = range.start.max(cursor);
        if start >= range.end {
            continue;
        }
        normalized.push(HighlightRange::new(start, range.end, range.kind));
        cursor = range.end;
    }
    normalized
}

fn highlight_token(
    token: &rnix::SyntaxToken,
    source: &str,
    frames: &[LexFrame],
    ranges: &mut Vec<HighlightRange>,
) {
    let text_range = token.text_range();
    let start = usize::from(text_range.start());
    let end = usize::from(text_range.end());
    if start >= end
        || end > source.len()
        || !source.is_char_boundary(start)
        || !source.is_char_boundary(end)
    {
        return;
    }
    let text = &source[start..end];
    let kind = match token.kind() {
        SyntaxKind::TOKEN_COMMENT => HighlightKind::Comment,
        SyntaxKind::TOKEN_WHITESPACE => HighlightKind::Whitespace,
        SyntaxKind::TOKEN_ASSERT
        | SyntaxKind::TOKEN_ELSE
        | SyntaxKind::TOKEN_IF
        | SyntaxKind::TOKEN_IN
        | SyntaxKind::TOKEN_INHERIT
        | SyntaxKind::TOKEN_LET
        | SyntaxKind::TOKEN_OR
        | SyntaxKind::TOKEN_REC
        | SyntaxKind::TOKEN_THEN
        | SyntaxKind::TOKEN_WITH => HighlightKind::Keyword,
        SyntaxKind::TOKEN_IDENT => {
            if is_attribute_key(token) {
                HighlightKind::Attribute
            } else if matches!(text, "true" | "false" | "null") {
                HighlightKind::Constant
            } else {
                HighlightKind::Identifier
            }
        }
        SyntaxKind::TOKEN_FLOAT | SyntaxKind::TOKEN_INTEGER => HighlightKind::Number,
        SyntaxKind::TOKEN_PATH => HighlightKind::Path,
        SyntaxKind::TOKEN_URI => HighlightKind::Uri,
        SyntaxKind::TOKEN_STRING_START | SyntaxKind::TOKEN_STRING_END => HighlightKind::String,
        SyntaxKind::TOKEN_STRING_CONTENT => {
            let multiline = containing_string_is_multiline(token);
            split_string_content(start, text, multiline, ranges);
            return;
        }
        SyntaxKind::TOKEN_INTERPOL_START | SyntaxKind::TOKEN_INTERPOL_END => {
            HighlightKind::Interpolation
        }
        SyntaxKind::TOKEN_L_BRACE
        | SyntaxKind::TOKEN_R_BRACE
        | SyntaxKind::TOKEN_L_BRACK
        | SyntaxKind::TOKEN_R_BRACK
        | SyntaxKind::TOKEN_L_PAREN
        | SyntaxKind::TOKEN_R_PAREN
        | SyntaxKind::TOKEN_COMMA
        | SyntaxKind::TOKEN_SEMICOLON
        | SyntaxKind::TOKEN_DOT
        | SyntaxKind::TOKEN_COLON
        | SyntaxKind::TOKEN_AT
        | SyntaxKind::TOKEN_ELLIPSIS => HighlightKind::Punctuation,
        SyntaxKind::TOKEN_ASSIGN
        | SyntaxKind::TOKEN_CONCAT
        | SyntaxKind::TOKEN_INVERT
        | SyntaxKind::TOKEN_UPDATE
        | SyntaxKind::TOKEN_ADD
        | SyntaxKind::TOKEN_SUB
        | SyntaxKind::TOKEN_MUL
        | SyntaxKind::TOKEN_DIV
        | SyntaxKind::TOKEN_AND_AND
        | SyntaxKind::TOKEN_EQUAL
        | SyntaxKind::TOKEN_IMPLICATION
        | SyntaxKind::TOKEN_LESS
        | SyntaxKind::TOKEN_LESS_OR_EQ
        | SyntaxKind::TOKEN_MORE
        | SyntaxKind::TOKEN_MORE_OR_EQ
        | SyntaxKind::TOKEN_NOT_EQUAL
        | SyntaxKind::TOKEN_OR_OR
        | SyntaxKind::TOKEN_QUESTION => HighlightKind::Operator,
        SyntaxKind::TOKEN_ERROR => {
            highlight_error_token(token, start, text, frames, ranges);
            return;
        }
        _ => HighlightKind::Other,
    };
    ranges.push(HighlightRange::new(start, end, kind));
}

fn is_attribute_key(token: &rnix::SyntaxToken) -> bool {
    let Some(parent) = token.parent() else {
        return false;
    };
    if parent.kind() != SyntaxKind::NODE_IDENT {
        return false;
    }
    let Some(grandparent) = parent.parent() else {
        return false;
    };
    matches!(
        grandparent.kind(),
        SyntaxKind::NODE_ATTRPATH | SyntaxKind::NODE_INHERIT
    )
}

fn containing_string_is_multiline(token: &rnix::SyntaxToken) -> bool {
    let Some(string_node) = token
        .parent_ancestors()
        .find(|ancestor| ancestor.kind() == SyntaxKind::NODE_STRING)
    else {
        return false;
    };
    string_node
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|child| child.kind() == SyntaxKind::TOKEN_STRING_START)
        .map(|start_token| start_token.text() == "''")
        .unwrap_or(false)
}

enum ErrorContext {
    String,
    Path,
    Code,
}

fn error_ancestor_context(token: &rnix::SyntaxToken) -> ErrorContext {
    for ancestor in token.parent_ancestors() {
        match ancestor.kind() {
            SyntaxKind::NODE_INTERPOL => return ErrorContext::Code,
            SyntaxKind::NODE_STRING => return ErrorContext::String,
            SyntaxKind::NODE_PATH => return ErrorContext::Path,
            _ => {}
        }
    }
    ErrorContext::Code
}

fn highlight_error_token(
    token: &rnix::SyntaxToken,
    start: usize,
    text: &str,
    frames: &[LexFrame],
    ranges: &mut Vec<HighlightRange>,
) {
    if let Some(LexFrame::String { multiline }) = frames.last() {
        split_string_content(start, text, *multiline, ranges);
        return;
    }
    match error_ancestor_context(token) {
        ErrorContext::String => {
            let multiline = containing_string_is_multiline(token);
            split_string_content(start, text, multiline, ranges);
        }
        ErrorContext::Path => {
            ranges.push(HighlightRange::new(
                start,
                start + text.len(),
                HighlightKind::Path,
            ));
        }
        ErrorContext::Code => {
            let kind = if text.starts_with("/*") {
                HighlightKind::Comment
            } else {
                HighlightKind::Other
            };
            ranges.push(HighlightRange::new(start, start + text.len(), kind));
        }
    }
}

fn split_string_content(
    start: usize,
    text: &str,
    multiline: bool,
    ranges: &mut Vec<HighlightRange>,
) {
    if text.is_empty() {
        return;
    }
    if multiline {
        split_multiline_string_content(start, text, ranges);
    } else {
        split_quoted_string_content(start, text, ranges);
    }
}

fn split_quoted_string_content(start: usize, text: &str, ranges: &mut Vec<HighlightRange>) {
    let mut segment_start = 0usize;
    let mut index = 0usize;
    while index < text.len() {
        let Some(ch) = text[index..].chars().next() else {
            break;
        };
        if ch == '\\' {
            if segment_start < index {
                ranges.push(HighlightRange::new(
                    start + segment_start,
                    start + index,
                    HighlightKind::String,
                ));
            }
            let escape_start = index;
            index += ch.len_utf8();
            if index < text.len() {
                if let Some(next) = text[index..].chars().next() {
                    index += next.len_utf8();
                }
            }
            ranges.push(HighlightRange::new(
                start + escape_start,
                start + index,
                HighlightKind::StringEscape,
            ));
            segment_start = index;
        } else {
            index += ch.len_utf8();
        }
    }
    if segment_start < text.len() {
        ranges.push(HighlightRange::new(
            start + segment_start,
            start + text.len(),
            HighlightKind::String,
        ));
    }
}

fn split_multiline_string_content(start: usize, text: &str, ranges: &mut Vec<HighlightRange>) {
    let bytes = text.as_bytes();
    let mut segment_start = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'\''
            && index + 1 < bytes.len()
            && bytes[index + 1] == b'\''
            && index + 2 < bytes.len()
        {
            let escape_end = match bytes[index + 2] {
                b'\'' | b'$' => Some(index + 3),
                b'\\' => {
                    let next_start = index + 3;
                    if next_start < text.len() {
                        text[next_start..]
                            .chars()
                            .next()
                            .map(|ch| Some(next_start + ch.len_utf8()))
                            .unwrap_or(Some(next_start))
                    } else {
                        Some(next_start)
                    }
                }
                _ => None,
            };
            if let Some(escape_end) = escape_end {
                if segment_start < index {
                    ranges.push(HighlightRange::new(
                        start + segment_start,
                        start + index,
                        HighlightKind::String,
                    ));
                }
                ranges.push(HighlightRange::new(
                    start + index,
                    start + escape_end,
                    HighlightKind::StringEscape,
                ));
                index = escape_end;
                segment_start = escape_end;
                continue;
            }
        }
        let Some(ch) = text[index..].chars().next() else {
            break;
        };
        index += ch.len_utf8();
    }
    if segment_start < text.len() {
        ranges.push(HighlightRange::new(
            start + segment_start,
            start + text.len(),
            HighlightKind::String,
        ));
    }
}
