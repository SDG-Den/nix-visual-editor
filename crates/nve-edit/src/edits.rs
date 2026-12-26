use nve_model::{
    DocumentModel, ModelNode, Span, CLASS_CONTAINER, CLASS_EXPRESSION, CLASS_FIELD_ROW,
    KIND_LITERAL_ATTRSET, KIND_VIRTUAL_CONTAINER,
};
use nve_syntax::{indentation_at, line_end, line_start};
use std::collections::HashSet;

fn node<'a>(model: &'a DocumentModel, id: &str) -> Result<&'a ModelNode, String> {
    model
        .node(id)
        .ok_or_else(|| format!("node not found: {id}"))
}

fn slice<'a>(source: &'a str, span: Span) -> Result<&'a str, String> {
    if span.start > span.end
        || span.end > source.len()
        || !source.is_char_boundary(span.start)
        || !source.is_char_boundary(span.end)
    {
        return Err(format!(
            "invalid span {}..{} for source length {}",
            span.start,
            span.end,
            source.len()
        ));
    }
    Ok(&source[span.start..span.end])
}

fn replace_span(source: &str, span: Span, replacement: &str) -> Result<String, String> {
    slice(source, span)?;
    let mut out = String::with_capacity(source.len() + replacement.len());
    out.push_str(&source[..span.start]);
    out.push_str(replacement);
    out.push_str(&source[span.end..]);
    Ok(out)
}

fn insert_at(source: &str, offset: usize, text: &str) -> Result<String, String> {
    if offset > source.len() || !source.is_char_boundary(offset) {
        return Err(format!("invalid insertion offset {offset}"));
    }
    let mut out = String::with_capacity(source.len() + text.len());
    out.push_str(&source[..offset]);
    out.push_str(text);
    out.push_str(&source[offset..]);
    Ok(out)
}

fn remove_ranges(source: &str, ranges: &[(usize, usize)]) -> Result<String, String> {
    if ranges.is_empty() {
        return Ok(source.to_string());
    }
    let mut cleaned: Vec<(usize, usize)> = Vec::new();
    for &(start, end) in ranges {
        if start > end
            || end > source.len()
            || !source.is_char_boundary(start)
            || !source.is_char_boundary(end)
        {
            return Err(format!("invalid removal range {start}..{end}"));
        }
        if start == end {
            continue;
        }
        cleaned.push((start, end));
    }
    cleaned.sort_by_key(|range| range.0);
    for pair in cleaned.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err("overlapping edit ranges".to_string());
        }
    }
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0usize;
    for (start, end) in cleaned {
        if start < cursor {
            return Err("overlapping edit ranges".to_string());
        }
        out.push_str(&source[cursor..start]);
        cursor = end;
    }
    out.push_str(&source[cursor..]);
    Ok(out)
}

fn is_space_or_tab(ch: char) -> bool {
    ch == ' ' || ch == '\t' || ch == '\r'
}

fn full_line_range(source: &str, span: Span) -> Result<(usize, usize), String> {
    slice(source, span)?;
    let start = line_start(source, span.start);
    let end = if span.end > span.start && source.as_bytes().get(span.end - 1) == Some(&b'\n') {
        span.end
    } else {
        let end_of_line = line_end(source, span.end);
        if end_of_line < source.len() {
            end_of_line + 1
        } else {
            end_of_line
        }
    };
    Ok((start, end))
}

fn own_line_range(source: &str, span: Span) -> Option<(usize, usize)> {
    slice(source, span).ok()?;
    let line_begin = line_start(source, span.start);
    let before = source.get(line_begin..span.start)?;
    if !before.chars().all(is_space_or_tab) {
        return None;
    }
    let line_finish = line_end(source, span.end);
    let after = source.get(span.end..line_finish)?;
    if !after.chars().all(is_space_or_tab) {
        return None;
    }
    let end = if line_finish < source.len() {
        line_finish + 1
    } else {
        line_finish
    };
    Some((line_begin, end))
}

fn owned_comment_range(source: &str, node: &ModelNode) -> Option<(usize, usize)> {
    let span = node
        .comment_block_span
        .filter(|span| span.len() > 0)
        .or_else(|| {
            if node.comments.is_empty() {
                None
            } else {
                nve_syntax::leading_comment_block(source, node.span.start)
                    .map(|(span, _)| span)
                    .filter(|span| span.len() > 0)
            }
        })?;
    full_line_range(source, span).ok()
}

fn node_indent(source: &str, node: &ModelNode) -> String {
    indentation_at(source, node.span.start.min(source.len()))
}

/// Parse and validate an attribute name or dotted attribute path.
pub fn validate_attr_path(name: &str) -> Result<Vec<String>, String> {
    if name.is_empty() {
        return Err("attribute name is empty".to_string());
    }
    if name.chars().any(|ch| {
        ch.is_whitespace() || matches!(ch, ';' | '{' | '}' | '=' | '#' | '\n' | '\r' | '\0')
    }) {
        return Err(format!("invalid attribute name: {name}"));
    }
    if name.contains("${") {
        return Err(format!("dynamic attribute names are not allowed: {name}"));
    }
    let raw = split_attrpath_raw(name)?;
    let mut path = Vec::new();
    for segment in raw {
        if segment.starts_with('"') {
            if segment.len() < 2 || !segment.ends_with('"') {
                return Err(format!("unterminated quoted attribute segment: {segment}"));
            }
            let inner = &segment[1..segment.len() - 1];
            if inner.contains("${") {
                return Err(format!("dynamic attribute names are not allowed: {name}"));
            }
            path.push(inner.to_string());
        } else {
            let mut chars = segment.chars();
            let first = chars
                .next()
                .ok_or_else(|| format!("empty attribute segment in {name}"))?;
            if !(first.is_ascii_alphabetic() || first == '_') {
                return Err(format!("invalid attribute name: {segment}"));
            }
            if !segment
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '\'')
            {
                return Err(format!("invalid attribute name: {segment}"));
            }
            path.push(segment);
        }
    }
    if path.is_empty() {
        return Err("attribute path is empty".to_string());
    }
    Ok(path)
}

fn split_attrpath_raw(text: &str) -> Result<Vec<String>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("empty attribute path".to_string());
    }
    let bytes = text.as_bytes();
    let mut segments = Vec::new();
    let mut index = 0usize;
    loop {
        if index >= bytes.len() {
            return Err("empty attribute path segment".to_string());
        }
        let start = index;
        if bytes[index] == b'"' {
            index += 1;
            let mut escaped = false;
            let mut closed = false;
            while index < bytes.len() {
                let byte = bytes[index];
                if escaped {
                    escaped = false;
                    index += 1;
                } else if byte == b'\\' {
                    escaped = true;
                    index += 1;
                } else if byte == b'"' {
                    index += 1;
                    closed = true;
                    break;
                } else {
                    index += 1;
                }
            }
            if !closed {
                return Err("unterminated quoted attribute segment".to_string());
            }
        } else {
            while index < bytes.len() && bytes[index] != b'.' {
                index += 1;
            }
        }
        let segment = text[start..index].trim();
        if segment.is_empty() {
            return Err("empty attribute path segment".to_string());
        }
        segments.push(segment.to_string());
        if index >= bytes.len() {
            break;
        }
        index += 1;
        if index >= bytes.len() {
            return Err("trailing dot in attribute path".to_string());
        }
    }
    Ok(segments)
}

fn child_ids<'a>(model: &'a DocumentModel, container: &ModelNode) -> Vec<&'a ModelNode> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for id in &container.children {
        if let Some(child) = model.node(id) {
            if seen.insert(child.id.clone()) {
                result.push(child);
            }
        }
    }
    if result.is_empty() {
        for child in &model.nodes {
            if child.parent.as_deref() == Some(container.id.as_str())
                && seen.insert(child.id.clone())
            {
                result.push(child);
            }
        }
    }
    result
}

fn collect_subtree_nodes<'a>(
    model: &'a DocumentModel,
    container: &ModelNode,
    visited: &mut HashSet<String>,
    out: &mut Vec<&'a ModelNode>,
) {
    for child in child_ids(model, container) {
        if child.id == container.id || !visited.insert(child.id.clone()) {
            continue;
        }
        if child.class == CLASS_FIELD_ROW || child.class == CLASS_CONTAINER {
            out.push(child);
        }
        if child.class == CLASS_CONTAINER {
            collect_subtree_nodes(model, child, visited, out);
        }
    }
}

fn relative_path(path: &[String], root_path: &[String]) -> Vec<String> {
    if path.len() >= root_path.len() && path[..root_path.len()] == *root_path {
        path[root_path.len()..].to_vec()
    } else {
        path.to_vec()
    }
}

fn container_binding_span(source: &str, container: &ModelNode) -> Result<Span, String> {
    let key = container
        .key_span
        .ok_or_else(|| "container has no binding key".to_string())?;
    slice(source, key)?;
    let value_span = container.span;
    slice(source, value_span)?;
    if value_span.end < key.start {
        return Err("container spans are invalid".to_string());
    }
    let rest = source
        .get(value_span.end..)
        .ok_or_else(|| "invalid container value span".to_string())?;
    let semicolon_offset = rest
        .find(';')
        .ok_or_else(|| "container binding has no terminating semicolon".to_string())?;
    let between = &rest[..semicolon_offset];
    if between.contains('\n') || between.contains('\r') {
        return Err("container binding semicolon is not local".to_string());
    }
    Ok(Span::new(key.start, value_span.end + semicolon_offset + 1))
}

pub fn edit_field(
    source: &str,
    model: &DocumentModel,
    field_id: &str,
    replacement: &str,
) -> Result<String, String> {
    let field = node(model, field_id)?;
    if field.class != CLASS_FIELD_ROW {
        return Err(format!("node {field_id} is not a field row"));
    }
    if replacement.trim().is_empty() {
        return Err("replacement value is empty".to_string());
    }
    let value_span = field
        .value_span
        .ok_or_else(|| format!("field {field_id} has no value span"))?;
    let current = slice(source, value_span)?;
    if current == replacement {
        return Ok(source.to_string());
    }
    replace_span(source, value_span, replacement)
}

pub fn edit_raw(source: &str, replacement: &str) -> Result<String, String> {
    if source == replacement {
        return Ok(source.to_string());
    }
    Ok(replacement.to_string())
}

pub fn add_field(
    source: &str,
    model: &DocumentModel,
    container_id: &str,
    name: &str,
    value: &str,
) -> Result<String, String> {
    let container = node(model, container_id)?;
    if container.class != CLASS_CONTAINER || container.kind != KIND_LITERAL_ATTRSET {
        return Err(format!("container {container_id} is not a literal attrset"));
    }
    let local_path = validate_attr_path(name)?;
    if value.trim().is_empty() {
        return Err("field value is empty".to_string());
    }
    let mut full_path = container.attr_path.clone();
    full_path.extend(local_path.iter().cloned());
    let mut descendants = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(container.id.clone());
    collect_subtree_nodes(model, container, &mut visited, &mut descendants);
    for child in descendants {
        if child.id == container.id {
            continue;
        }
        let rel = relative_path(&child.attr_path, &container.attr_path);
        let duplicate = rel == local_path
            || (rel.len() > local_path.len() && rel.starts_with(&local_path))
            || (local_path.len() > rel.len()
                && local_path.starts_with(&rel)
                && child.class == CLASS_FIELD_ROW);
        if duplicate {
            return Err(format!("attribute already exists: {}", full_path.join(".")));
        }
    }
    let span = container.span;
    let text = slice(source, span)?;
    let close_rel = text
        .rfind('}')
        .ok_or_else(|| format!("container {container_id} has no closing brace"))?;
    let close = span.start + close_rel;
    let line_begin = line_start(source, close);
    let before_close_on_line = &source[line_begin..close];
    let multiline = before_close_on_line.chars().all(is_space_or_tab) && line_begin > span.start;
    let new_source = if multiline {
        let closing_indent: String = before_close_on_line
            .chars()
            .filter(|ch| *ch == ' ' || *ch == '\t')
            .collect();
        let field_indent = format!("{closing_indent}  ");
        let insertion = format!("{field_indent}{name} = {value};\n");
        insert_at(source, line_begin, &insertion)?
    } else {
        let prefix_before_close = source
            .get(..close)
            .and_then(|prefix| prefix.chars().next_back());
        let needs_leading_space = !matches!(prefix_before_close, Some(ch) if ch.is_whitespace());
        let insertion = if needs_leading_space {
            format!(" {name} = {value}; ")
        } else {
            format!("{name} = {value}; ")
        };
        insert_at(source, close, &insertion)?
    };
    Ok(new_source)
}

pub fn delete_field(
    source: &str,
    model: &DocumentModel,
    node_id: &str,
    delete_comments: bool,
) -> Result<String, String> {
    let target = node(model, node_id)?;
    let is_field = target.class == CLASS_FIELD_ROW;
    let is_binding_container = target.class == CLASS_CONTAINER
        && target.kind == KIND_LITERAL_ATTRSET
        && target.id != "root";
    if !is_field && !is_binding_container {
        return Err(format!("node {node_id} cannot be deleted"));
    }
    let binding_span = if is_field {
        target.span
    } else {
        container_binding_span(source, target)?
    };
    slice(source, binding_span)?;
    let comment_range = if delete_comments {
        owned_comment_range(source, target)
    } else {
        None
    };
    let own = own_line_range(source, binding_span);
    if let Some((line_begin, line_end_incl)) = own {
        if !is_field && target.key_span.is_none() {
            return Err(format!("container {node_id} has no safe binding range"));
        }
        if let Some((comment_start, comment_end)) = comment_range {
            if comment_end <= line_begin {
                return remove_ranges(source, &[(comment_start, line_end_incl)]);
            }
            return remove_ranges(
                source,
                &[(comment_start, comment_end), (line_begin, line_end_incl)],
            );
        }
        return remove_ranges(source, &[(line_begin, line_end_incl)]);
    }
    if !is_field {
        return Err(format!(
            "container {node_id} is not on its own line and cannot be safely deleted"
        ));
    }
    let mut start = binding_span.start;
    let mut end = binding_span.end;
    if source
        .get(end..)
        .map(|rest| rest.starts_with(' '))
        .unwrap_or(false)
    {
        end += 1;
    } else if start > 0 && source[..start].ends_with(' ') {
        start -= 1;
    }
    let mut ranges = vec![(start, end)];
    if let Some(comment) = comment_range {
        ranges.push(comment);
    }
    remove_ranges(source, &ranges)
}

pub fn rename_field(
    source: &str,
    model: &DocumentModel,
    field_id: &str,
    new_name: &str,
) -> Result<String, String> {
    let field = node(model, field_id)?;
    if field.class != CLASS_FIELD_ROW {
        return Err(format!("node {field_id} is not a field row"));
    }
    let new_segments = validate_attr_path(new_name)?;
    let key_span = field
        .key_span
        .ok_or_else(|| format!("field {field_id} has no key span"))?;
    let old_key_text = slice(source, key_span)?.trim();
    if old_key_text == new_name {
        return Ok(source.to_string());
    }
    let old_segments = validate_attr_path(old_key_text).unwrap_or_else(|_| field.attr_path.clone());
    let new_full = if field.attr_path.len() >= old_segments.len()
        && field.attr_path[field.attr_path.len() - old_segments.len()..] == old_segments[..]
    {
        let mut full = field.attr_path[..field.attr_path.len() - old_segments.len()].to_vec();
        full.extend(new_segments.iter().cloned());
        full
    } else {
        new_segments.clone()
    };

    let siblings: Vec<&ModelNode> = if let Some(parent_id) = field.parent.as_deref() {
        if let Some(parent) = model.node(parent_id) {
            let mut siblings = Vec::new();
            let mut seen = HashSet::new();
            for id in &parent.children {
                if id == field_id {
                    continue;
                }
                if let Some(sibling) = model.node(id) {
                    if seen.insert(sibling.id.clone()) {
                        siblings.push(sibling);
                    }
                }
            }
            if siblings.is_empty() {
                for candidate in &model.nodes {
                    if candidate.parent.as_deref() == Some(parent_id)
                        && candidate.id != field_id
                        && seen.insert(candidate.id.clone())
                    {
                        siblings.push(candidate);
                    }
                }
            }
            siblings
        } else {
            model
                .nodes
                .iter()
                .filter(|candidate| {
                    candidate.id != field_id
                        && candidate.parent.as_deref() == field.parent.as_deref()
                })
                .collect()
        }
    } else {
        model
            .nodes
            .iter()
            .filter(|candidate| {
                candidate.id != field_id && candidate.parent.is_none() && candidate.id != model.root
            })
            .collect()
    };
    for sibling in siblings {
        if sibling.class != CLASS_FIELD_ROW && sibling.class != CLASS_CONTAINER {
            continue;
        }
        if sibling.attr_path == new_full
            || (sibling.attr_path.len() > new_full.len()
                && sibling.attr_path.starts_with(&new_full))
        {
            return Err(format!("attribute already exists: {}", new_full.join(".")));
        }
    }
    for candidate in &model.nodes {
        if candidate.id == field.id {
            continue;
        }
        if candidate.class != CLASS_FIELD_ROW && candidate.class != CLASS_CONTAINER {
            continue;
        }
        let duplicate = candidate.attr_path == new_full
            || (candidate.attr_path.len() > new_full.len()
                && candidate.attr_path.starts_with(&new_full))
            || (candidate.class == CLASS_FIELD_ROW
                && new_full.len() > candidate.attr_path.len()
                && new_full.starts_with(&candidate.attr_path));
        if duplicate {
            return Err(format!("attribute already exists: {}", new_full.join(".")));
        }
    }
    replace_span(source, key_span, new_name)
}

pub fn add_list_item(
    source: &str,
    model: &DocumentModel,
    list_id: &str,
    value: &str,
) -> Result<String, String> {
    let list = node(model, list_id)?;
    if list.class != CLASS_EXPRESSION || list.kind != "list" {
        return Err(format!("node {list_id} is not a list"));
    }
    if value.trim().is_empty() {
        return Err("list item value is empty".to_string());
    }
    let span = list.span;
    let text = slice(source, span)?;
    let close_rel = text
        .rfind(']')
        .ok_or_else(|| format!("list {list_id} has no closing bracket"))?;
    let close = span.start + close_rel;
    let line_begin = line_start(source, close);
    let before_close_on_line = &source[line_begin..close];
    let multiline = before_close_on_line.chars().all(is_space_or_tab) && line_begin > span.start;
    let new_source = if multiline {
        let list_indent = node_indent(source, list);
        let mut element_indent = None;
        for child_id in &list.children {
            if let Some(child) = model.node(child_id) {
                let child_line_begin = line_start(source, child.span.start);
                if let Some(prefix) = source.get(child_line_begin..child.span.start) {
                    if prefix.chars().all(is_space_or_tab) {
                        element_indent = Some(prefix.to_string());
                        break;
                    }
                }
            }
        }
        let element_indent = element_indent.unwrap_or_else(|| format!("{list_indent}  "));
        let insertion = format!("{element_indent}{value}\n");
        insert_at(source, line_begin, &insertion)?
    } else {
        let previous = source
            .get(..close)
            .and_then(|prefix| prefix.chars().next_back());
        let insertion = match previous {
            Some('[') => format!(" {value} "),
            Some(ch) if ch.is_whitespace() => format!("{value} "),
            _ => format!(" {value}"),
        };
        insert_at(source, close, &insertion)?
    };
    Ok(new_source)
}

pub fn remove_list_item(
    source: &str,
    model: &DocumentModel,
    item_id: &str,
) -> Result<String, String> {
    let item = node(model, item_id)?;
    let parent = item
        .parent
        .as_deref()
        .and_then(|parent_id| model.node(parent_id))
        .ok_or_else(|| format!("node {item_id} is not a list item"))?;
    if parent.class != CLASS_EXPRESSION || parent.kind != "list" {
        return Err(format!("node {item_id} is not a list item"));
    }
    let span = item.span;
    slice(source, span)?;
    let comment_range = owned_comment_range(source, item);
    if let Some((line_begin, line_end_incl)) = own_line_range(source, span) {
        if let Some((comment_start, comment_end)) = comment_range {
            if comment_end <= line_begin {
                return remove_ranges(source, &[(comment_start, line_end_incl)]);
            }
            return remove_ranges(
                source,
                &[(comment_start, comment_end), (line_begin, line_end_incl)],
            );
        }
        return remove_ranges(source, &[(line_begin, line_end_incl)]);
    }
    let mut ranges = vec![(span.start, span.end)];
    if let Some(comment) = comment_range {
        ranges.push(comment);
    }
    remove_ranges(source, &ranges)
}

pub fn reorder_list_item(
    source: &str,
    model: &DocumentModel,
    list_id: &str,
    from_index: usize,
    to_index: usize,
) -> Result<String, String> {
    let list = node(model, list_id)?;
    if list.class != CLASS_EXPRESSION || list.kind != "list" {
        return Err(format!("node {list_id} is not a list"));
    }
    let children: Vec<&ModelNode> = list
        .children
        .iter()
        .filter_map(|id| model.node(id))
        .collect();
    if children.len() != list.children.len() {
        return Err(format!("list {list_id} has unresolved children"));
    }
    if from_index >= children.len() || to_index >= children.len() {
        return Err(format!(
            "list index out of range: from {from_index}, to {to_index}, length {}",
            children.len()
        ));
    }
    if from_index == to_index {
        return Ok(source.to_string());
    }
    let chunks: Vec<(usize, usize)> = children
        .iter()
        .map(|child| element_chunk_range(source, list, child))
        .collect::<Result<_, _>>()?;
    let (mut start_a, end_a) = chunks[from_index];
    let (start_b, end_b) = chunks[to_index];
    let (first_start, first_end, second_start, second_end) = if start_a < start_b {
        (start_a, end_a, start_b, end_b)
    } else {
        (start_b, end_b, start_a, end_a)
    };
    if first_end > second_start {
        return Err("list element chunks overlap".to_string());
    }
    start_a = first_start;
    let _ = start_a;
    let mut out = String::with_capacity(source.len());
    out.push_str(&source[..first_start]);
    out.push_str(&source[second_start..second_end]);
    out.push_str(&source[first_end..second_start]);
    out.push_str(&source[first_start..first_end]);
    out.push_str(&source[second_end..]);
    Ok(out)
}

fn element_chunk_range(
    source: &str,
    list: &ModelNode,
    child: &ModelNode,
) -> Result<(usize, usize), String> {
    slice(source, child.span)?;
    let mut start = child.span.start;
    let line_begin = line_start(source, child.span.start);
    let prefix = source
        .get(line_begin..child.span.start)
        .ok_or_else(|| "invalid list element span".to_string())?;
    if prefix.chars().all(is_space_or_tab) {
        start = line_begin;
    }
    if let Some((comment_start, _)) = owned_comment_range(source, child) {
        let comment_line = line_start(source, comment_start);
        if comment_line >= list.span.start && comment_line <= start {
            start = comment_line;
        }
    }
    if start < list.span.start + 1 {
        start = child.span.start;
    }
    if start > child.span.end {
        return Err("invalid list element chunk".to_string());
    }
    Ok((start, child.span.end))
}

fn comment_eligible(node: &ModelNode) -> Result<(), String> {
    if node.kind == KIND_VIRTUAL_CONTAINER {
        return Err("virtual containers cannot own comments".to_string());
    }
    if !matches!(
        node.class.as_str(),
        CLASS_FIELD_ROW | CLASS_CONTAINER | CLASS_EXPRESSION
    ) {
        return Err(format!("node {} is not comment-eligible", node.id));
    }
    if node.comment_anchor.is_none() {
        return Err(format!("node {} has no comment anchor", node.id));
    }
    Ok(())
}

fn format_comment_lines(comment: &str, indent: &str) -> Vec<String> {
    let trimmed_end = comment.trim_end_matches(['\n', '\r']);
    trimmed_end
        .split('\n')
        .map(|raw| {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            let without_ws = line.trim_start_matches([' ', '\t']);
            let after_hash = without_ws.strip_prefix('#').unwrap_or(without_ws);
            let content = after_hash
                .strip_prefix(' ')
                .unwrap_or(after_hash)
                .trim_end();
            let body = if content.is_empty() {
                "#".to_string()
            } else {
                format!("# {content}")
            };
            format!("{indent}{body}\n")
        })
        .collect()
}

fn insert_comment_block(
    source: &str,
    node: &ModelNode,
    comment: &str,
    append: bool,
) -> Result<String, String> {
    comment_eligible(node)?;
    if comment.trim().is_empty() {
        if append {
            return Err("comment is empty".to_string());
        }
        return remove_node_comment(source, node);
    }
    let indent = node_indent(source, node);
    let rendered = format_comment_lines(comment, &indent).concat();
    if let Some((start, end)) = owned_comment_range(source, node) {
        if append {
            insert_at(source, end, &rendered)
        } else {
            let mut out = String::with_capacity(source.len() + rendered.len());
            out.push_str(&source[..start]);
            out.push_str(&rendered);
            out.push_str(&source[end..]);
            Ok(out)
        }
    } else {
        let anchor = node
            .comment_anchor
            .ok_or_else(|| format!("node {} has no comment anchor", node.id))?;
        if anchor.start > source.len() || !source.is_char_boundary(anchor.start) {
            return Err(format!("invalid comment anchor for node {}", node.id));
        }
        let line_begin = line_start(source, anchor.start);
        let insertion = match source.get(line_begin..anchor.start) {
            Some(prefix) if prefix.chars().all(is_space_or_tab) => line_begin,
            _ => anchor.start,
        };
        insert_at(source, insertion, &rendered)
    }
}

pub fn set_comment(
    source: &str,
    model: &DocumentModel,
    node_id: &str,
    comment: &str,
) -> Result<String, String> {
    let target = node(model, node_id)?;
    if comment.trim().is_empty() {
        comment_eligible(target)?;
        return remove_node_comment(source, target);
    }
    insert_comment_block(source, target, comment, false)
}

pub fn add_comment(
    source: &str,
    model: &DocumentModel,
    node_id: &str,
    comment: &str,
) -> Result<String, String> {
    let target = node(model, node_id)?;
    insert_comment_block(source, target, comment, true)
}

pub fn delete_comment(
    source: &str,
    model: &DocumentModel,
    node_id: &str,
) -> Result<String, String> {
    let target = node(model, node_id)?;
    comment_eligible(target)?;
    let has_block = target
        .comment_block_span
        .map(|span| span.len() > 0)
        .unwrap_or(false)
        || !target.comments.is_empty();
    let range = if has_block {
        owned_comment_range(source, target)
    } else {
        None
    };
    match range {
        Some((start, end)) => remove_ranges(source, &[(start, end)]),
        None => Err("no comment".to_string()),
    }
}

fn remove_node_comment(source: &str, target: &ModelNode) -> Result<String, String> {
    let has_block = target
        .comment_block_span
        .map(|span| span.len() > 0)
        .unwrap_or(false)
        || !target.comments.is_empty();
    let range = if has_block {
        owned_comment_range(source, target)
    } else {
        None
    };
    match range {
        Some((start, end)) => remove_ranges(source, &[(start, end)]),
        None => Err("no comment".to_string()),
    }
}

pub fn convert_flat_to_nested(
    source: &str,
    model: &DocumentModel,
    field_id: &str,
) -> Result<String, String> {
    let field = node(model, field_id)?;
    if field.class != CLASS_FIELD_ROW {
        return Err(format!("node {field_id} is not a field row"));
    }
    if field.attr_path.len() <= 1 {
        return Err(format!("field {field_id} is not a flat attribute path"));
    }
    let key_span = field
        .key_span
        .ok_or_else(|| format!("field {field_id} has no key span"))?;
    let key_text = slice(source, key_span)?.trim();
    let raw_segments = split_attrpath_raw(key_text)?;
    if raw_segments.len() <= 1 {
        return Err(format!("field {field_id} is not a dotted binding"));
    }
    let value_text = if let Some(value_span) = field.value_span {
        slice(source, value_span)?.to_string()
    } else if let Some(value_text) = &field.value_text {
        value_text.clone()
    } else {
        return Err(format!("field {field_id} has no value text"));
    };
    let own_line = own_line_range(source, field.span).is_some();
    let base_indent = indentation_at(source, field.span.start.min(source.len()));
    let replacement = if own_line {
        render_nested_multiline(&raw_segments, &value_text, &base_indent)
    } else {
        render_nested_inline(&raw_segments, &value_text)
    };
    replace_span(source, field.span, &replacement)
}

fn render_nested_multiline(segments: &[String], value: &str, base_indent: &str) -> String {
    let count = segments.len();
    let mut out = String::new();
    out.push_str(&segments[0]);
    out.push_str(" = {\n");
    for index in 1..count {
        let indent = format!("{}{}", base_indent, "  ".repeat(index));
        out.push_str(&indent);
        out.push_str(&segments[index]);
        if index == count - 1 {
            out.push_str(" = ");
            out.push_str(value);
            out.push_str(";\n");
        } else {
            out.push_str(" = {\n");
        }
    }
    for level in (0..count - 1).rev() {
        let indent = format!("{}{}", base_indent, "  ".repeat(level));
        out.push_str(&indent);
        out.push_str("};");
        if level > 0 {
            out.push('\n');
        }
    }
    out
}

fn render_nested_inline(segments: &[String], value: &str) -> String {
    let count = segments.len();
    let mut out = String::new();
    for segment in &segments[..count - 1] {
        out.push_str(segment);
        out.push_str(" = { ");
    }
    out.push_str(&segments[count - 1]);
    out.push_str(" = ");
    out.push_str(value);
    out.push(';');
    for _ in 0..count - 1 {
        out.push_str(" };");
    }
    out
}

struct FlatEntry {
    rel_path: Vec<String>,
    value: String,
    comments: Vec<String>,
}

fn extract_comment_lines(source: &str, node: &ModelNode) -> Vec<String> {
    if let Some(span) = node.comment_block_span {
        if let Ok((start, end)) = full_line_range(source, span) {
            if let Some(text) = source.get(start..end) {
                let lines: Vec<String> = text
                    .lines()
                    .map(|line| line.trim_start_matches([' ', '\t']).trim_end().to_string())
                    .filter(|line| !line.is_empty())
                    .collect();
                if !lines.is_empty() {
                    return lines;
                }
            }
        }
    }
    node.comments
        .iter()
        .filter_map(|comment| {
            let text = comment.trim();
            if text.is_empty() {
                None
            } else if text.starts_with('#') {
                Some(text.to_string())
            } else {
                Some(format!("# {text}"))
            }
        })
        .collect()
}

fn collect_flat_entries(
    source: &str,
    model: &DocumentModel,
    container: &ModelNode,
    root_path: &[String],
    visited: &mut HashSet<String>,
    out: &mut Vec<FlatEntry>,
) -> Result<(), String> {
    if !visited.insert(container.id.clone()) {
        return Ok(());
    }
    for child in child_ids(model, container) {
        if child.id == container.id {
            continue;
        }
        if child.class == CLASS_FIELD_ROW {
            let mut rel = relative_path(&child.attr_path, root_path);
            if rel.is_empty() {
                if let Some(key_span) = child.key_span {
                    let key_text = slice(source, key_span)?.trim();
                    rel = split_attrpath_raw(key_text)
                        .map(|segments| {
                            segments
                                .into_iter()
                                .map(|segment| segment.trim_matches('"').to_string())
                                .collect()
                        })
                        .unwrap_or_default();
                }
            }
            if rel.is_empty() && child.name.is_none() {
                continue;
            }
            if rel.is_empty() {
                if let Some(name) = &child.name {
                    rel.push(name.clone());
                }
            }
            let value = if let Some(value_span) = child.value_span {
                slice(source, value_span)?.to_string()
            } else if let Some(value_text) = &child.value_text {
                value_text.clone()
            } else {
                return Err(format!("field {} has no value text", child.id));
            };
            out.push(FlatEntry {
                rel_path: rel,
                value,
                comments: extract_comment_lines(source, child),
            });
        } else if child.class == CLASS_CONTAINER {
            match child.kind.as_str() {
                KIND_LITERAL_ATTRSET => {
                    let mut temp = Vec::new();
                    collect_flat_entries(source, model, child, root_path, visited, &mut temp)?;
                    if temp.is_empty() {
                        let rel = relative_path(&child.attr_path, root_path);
                        if rel.is_empty() {
                            continue;
                        }
                        let value = slice(source, child.span)?.to_string();
                        let comments = extract_comment_lines(source, child);
                        out.push(FlatEntry {
                            rel_path: rel,
                            value,
                            comments,
                        });
                    } else {
                        let container_comments = extract_comment_lines(source, child);
                        if !container_comments.is_empty() {
                            let mut combined = container_comments;
                            combined.extend(temp[0].comments.clone());
                            temp[0].comments = combined;
                        }
                        out.extend(temp);
                    }
                }
                KIND_VIRTUAL_CONTAINER => {
                    collect_flat_entries(source, model, child, root_path, visited, out)?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn render_flat_lines(base_key: &str, entries: &[FlatEntry], indent: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for entry in entries {
        for comment in &entry.comments {
            lines.push(format!("{indent}{comment}"));
        }
        let mut key = base_key.to_string();
        if !entry.rel_path.is_empty() {
            if !key.is_empty() {
                key.push('.');
            }
            key.push_str(&entry.rel_path.join("."));
        }
        lines.push(format!("{indent}{key} = {};", entry.value));
    }
    lines
}

pub fn convert_nested_to_flat(
    source: &str,
    model: &DocumentModel,
    container_id: &str,
) -> Result<String, String> {
    let container = node(model, container_id)?;
    if container.class != CLASS_CONTAINER
        || container.kind != KIND_LITERAL_ATTRSET
        || container.id == "root"
        || container.attr_path.is_empty()
    {
        return Err(format!(
            "container {container_id} is not a literal binding attrset"
        ));
    }
    let key_span = container
        .key_span
        .ok_or_else(|| format!("container {container_id} has no binding key"))?;
    let base_key = slice(source, key_span)?.trim().to_string();
    let mut entries = Vec::new();
    let mut visited = HashSet::new();
    collect_flat_entries(
        source,
        model,
        container,
        &container.attr_path,
        &mut visited,
        &mut entries,
    )?;
    if entries.is_empty() {
        return Err(format!(
            "container {container_id} has no bindings to flatten"
        ));
    }
    let indent = indentation_at(source, key_span.start);
    let lines = render_flat_lines(&base_key, &entries, &indent);
    let binding_span = container_binding_span(source, container)?;
    let replacement =
        if let Some((line_begin, line_end_incl)) = own_line_range(source, binding_span) {
            let mut text = lines
                .iter()
                .map(|line| format!("{line}\n"))
                .collect::<String>();
            if line_end_incl == source.len() && !source.ends_with('\n') {
                if text.ends_with('\n') {
                    text.pop();
                }
            }
            return replace_span(source, Span::new(line_begin, line_end_incl), &text);
        } else {
            let mut text = String::new();
            for (index, line) in lines.iter().enumerate() {
                if index > 0 {
                    text.push('\n');
                }
                if index == 0 {
                    text.push_str(line.strip_prefix(&indent).unwrap_or(line));
                } else {
                    text.push_str(line);
                }
            }
            text
        };
    replace_span(source, binding_span, &replacement)
}
