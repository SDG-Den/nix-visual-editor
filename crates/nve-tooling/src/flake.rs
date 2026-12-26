use nve_model::Span;
use rnix::ast::{self, AstToken as _, HasEntry, InterpolPart};
use rowan::ast::AstNode as _;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub(crate) struct InputDecl {
    pub name: String,
    pub fields: BTreeMap<String, String>,
    pub span: Span,
}

impl InputDecl {
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(String::as_str)
    }
}

pub(crate) fn parse_flake_inputs(source: &str) -> Vec<InputDecl> {
    let parsed = rnix::Root::parse(source);
    let root = parsed.tree();
    let Some(expr) = root.expr() else {
        return Vec::new();
    };
    let Some(attrset) = top_attrset(&expr) else {
        return Vec::new();
    };
    let mut decls: BTreeMap<String, InputDecl> = BTreeMap::new();
    for entry in attrset.attrpath_values() {
        let Some(attrpath) = entry.attrpath() else {
            continue;
        };
        let Some(names) = attr_names(&attrpath) else {
            continue;
        };
        if names.first().map(String::as_str) != Some("inputs") {
            continue;
        }
        let span = node_span(entry.syntax());
        match names.len() {
            1 => {
                if let Some(ast::Expr::AttrSet(value)) = entry.value() {
                    collect_inputs_attrset(&value, None, span, &mut decls);
                }
            }
            2 => {
                let name = names[1].clone();
                match entry.value() {
                    Some(ast::Expr::AttrSet(value)) => {
                        collect_inputs_attrset(&value, Some(&name), span, &mut decls);
                    }
                    Some(value) => {
                        if let Some(text) = expr_to_string(&value) {
                            let decl = decls.entry(name.clone()).or_insert_with(|| InputDecl {
                                name,
                                fields: BTreeMap::new(),
                                span,
                            });
                            decl.fields.insert("url".to_string(), text);
                            merge_span(&mut decl.span, span);
                        }
                    }
                    None => {}
                }
            }
            _ => {
                let name = names[1].clone();
                let field = names[2..].join(".");
                if let Some(value) = entry.value() {
                    if let Some(text) = expr_to_string(&value) {
                        let decl = decls.entry(name.clone()).or_insert_with(|| InputDecl {
                            name,
                            fields: BTreeMap::new(),
                            span,
                        });
                        decl.fields.insert(field, text);
                        merge_span(&mut decl.span, span);
                    }
                }
            }
        }
    }
    decls.into_values().collect()
}

fn collect_inputs_attrset(
    attrset: &ast::AttrSet,
    input_name: Option<&str>,
    fallback_span: Span,
    decls: &mut BTreeMap<String, InputDecl>,
) {
    for entry in attrset.attrpath_values() {
        let Some(attrpath) = entry.attrpath() else {
            continue;
        };
        let Some(names) = attr_names(&attrpath) else {
            continue;
        };
        if names.is_empty() {
            continue;
        }
        let span = node_span(entry.syntax());
        match input_name {
            Some(name) => {
                let field = names.join(".");
                if let Some(value) = entry.value() {
                    if let Some(text) = expr_to_string(&value) {
                        let decl = decls.entry(name.to_string()).or_insert_with(|| InputDecl {
                            name: name.to_string(),
                            fields: BTreeMap::new(),
                            span: fallback_span,
                        });
                        decl.fields.insert(field, text);
                        merge_span(&mut decl.span, span);
                    }
                }
            }
            None => {
                let name = names[0].clone();
                if names.len() == 1 {
                    match entry.value() {
                        Some(ast::Expr::AttrSet(value)) => {
                            collect_inputs_attrset(&value, Some(&name), span, decls);
                        }
                        Some(value) => {
                            if let Some(text) = expr_to_string(&value) {
                                let decl = decls.entry(name.clone()).or_insert_with(|| InputDecl {
                                    name,
                                    fields: BTreeMap::new(),
                                    span,
                                });
                                decl.fields.insert("url".to_string(), text);
                                merge_span(&mut decl.span, span);
                            }
                        }
                        None => {}
                    }
                } else {
                    let field = names[1..].join(".");
                    if let Some(value) = entry.value() {
                        if let Some(text) = expr_to_string(&value) {
                            let decl = decls.entry(name.clone()).or_insert_with(|| InputDecl {
                                name,
                                fields: BTreeMap::new(),
                                span,
                            });
                            decl.fields.insert(field, text);
                            merge_span(&mut decl.span, span);
                        }
                    }
                }
            }
        }
    }
}

fn top_attrset(expr: &ast::Expr) -> Option<ast::AttrSet> {
    match expr {
        ast::Expr::AttrSet(attrset) => Some(attrset.clone()),
        ast::Expr::Paren(paren) => paren.expr().and_then(|inner| top_attrset(&inner)),
        ast::Expr::LetIn(let_in) => let_in.body().and_then(|inner| top_attrset(&inner)),
        _ => None,
    }
}

pub(crate) fn attr_names(attrpath: &ast::Attrpath) -> Option<Vec<String>> {
    let mut names = Vec::new();
    for attr in attrpath.attrs() {
        match attr {
            ast::Attr::Ident(ident) => names.push(ident.to_string()),
            ast::Attr::Str(string) => names.push(literal_string(&string)?),
            ast::Attr::Dynamic(_) => return None,
        }
    }
    Some(names)
}

pub(crate) fn literal_string(string: &ast::Str) -> Option<String> {
    let mut output = String::new();
    for part in string.normalized_parts() {
        match part {
            InterpolPart::Literal(text) => output.push_str(&text),
            InterpolPart::Interpolation(_) => return None,
        }
    }
    Some(output)
}

pub(crate) fn literal_path(path: &ast::Path) -> Option<String> {
    let mut output = String::new();
    for part in path.parts() {
        match part {
            InterpolPart::Literal(content) => output.push_str(&content.syntax().text().to_string()),
            InterpolPart::Interpolation(_) => return None,
        }
    }
    Some(output)
}

pub(crate) fn expr_to_string(expr: &ast::Expr) -> Option<String> {
    match expr {
        ast::Expr::Str(string) => literal_string(string),
        ast::Expr::Path(path) => literal_path(path),
        ast::Expr::Ident(ident) => Some(ident.to_string()),
        ast::Expr::Literal(literal) => Some(literal.to_string()),
        _ => None,
    }
}

pub(crate) fn node_span(node: &rnix::SyntaxNode) -> Span {
    let range = node.text_range();
    let start = u32::from(range.start()) as usize;
    let end = u32::from(range.end()) as usize;
    Span::new(start, end)
}

fn merge_span(target: &mut Span, other: Span) {
    target.start = target.start.min(other.start);
    target.end = target.end.max(other.end);
}
