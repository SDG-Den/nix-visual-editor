use crate::util;
use nve_model::Choice;
use nve_syntax::{HighlightKind, HighlightRange};
use nve_tooling::NixdDiagnostic;

pub const DIAGNOSTIC_TAG_NAMES: [&str; 4] = [
    "nve-diag-error",
    "nve-diag-warning",
    "nve-diag-info",
    "nve-diag-hint",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightStyle {
    pub foreground: &'static str,
    pub italic: bool,
    pub bold: bool,
    pub underline: bool,
}

pub fn highlight_tag_name(kind: HighlightKind) -> Option<&'static str> {
    match kind {
        HighlightKind::Comment => Some("nve-hl-comment"),
        HighlightKind::String => Some("nve-hl-string"),
        HighlightKind::StringEscape => Some("nve-hl-string-escape"),
        HighlightKind::Path => Some("nve-hl-path"),
        HighlightKind::Uri => Some("nve-hl-uri"),
        HighlightKind::Number => Some("nve-hl-number"),
        HighlightKind::Keyword => Some("nve-hl-keyword"),
        HighlightKind::Constant => Some("nve-hl-constant"),
        HighlightKind::Identifier => Some("nve-hl-identifier"),
        HighlightKind::Attribute => Some("nve-hl-attribute"),
        HighlightKind::Operator => Some("nve-hl-operator"),
        HighlightKind::Punctuation => Some("nve-hl-punctuation"),
        HighlightKind::Interpolation => Some("nve-hl-interpolation"),
        HighlightKind::Whitespace | HighlightKind::Other => None,
    }
}

pub fn highlight_style(kind: HighlightKind) -> Option<HighlightStyle> {
    let style = match kind {
        HighlightKind::Comment => HighlightStyle {
            foreground: "#7f9f6f",
            italic: true,
            bold: false,
            underline: false,
        },
        HighlightKind::String => HighlightStyle {
            foreground: "#ce9178",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::StringEscape => HighlightStyle {
            foreground: "#e2c08d",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Path => HighlightStyle {
            foreground: "#6fd3c7",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Uri => HighlightStyle {
            foreground: "#4fc1ff",
            italic: false,
            bold: false,
            underline: true,
        },
        HighlightKind::Number => HighlightStyle {
            foreground: "#b5cea8",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Keyword => HighlightStyle {
            foreground: "#c586c0",
            italic: false,
            bold: true,
            underline: false,
        },
        HighlightKind::Constant => HighlightStyle {
            foreground: "#569cd6",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Identifier => HighlightStyle {
            foreground: "#d4d4d4",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Attribute => HighlightStyle {
            foreground: "#9cdcfe",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Operator => HighlightStyle {
            foreground: "#e0e0e0",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Punctuation => HighlightStyle {
            foreground: "#b0b8c4",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Interpolation => HighlightStyle {
            foreground: "#dcdcaa",
            italic: false,
            bold: false,
            underline: false,
        },
        HighlightKind::Whitespace | HighlightKind::Other => return None,
    };
    Some(style)
}

pub fn highlight_tag_names() -> Vec<&'static str> {
    [
        HighlightKind::Comment,
        HighlightKind::String,
        HighlightKind::StringEscape,
        HighlightKind::Path,
        HighlightKind::Uri,
        HighlightKind::Number,
        HighlightKind::Keyword,
        HighlightKind::Constant,
        HighlightKind::Identifier,
        HighlightKind::Attribute,
        HighlightKind::Operator,
        HighlightKind::Punctuation,
        HighlightKind::Interpolation,
    ]
    .into_iter()
    .filter_map(highlight_tag_name)
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagSpan {
    pub start_char: i32,
    pub end_char: i32,
    pub kind: HighlightKind,
}

/// Converts a character offset (as produced by GTK text iterators) into a
/// UTF-8 byte offset in `text`. Out-of-range offsets clamp to the text bounds.
pub fn char_to_byte_offset(text: &str, char_offset: i32) -> usize {
    if char_offset <= 0 {
        return 0;
    }
    let offset = char_offset as usize;
    text.char_indices()
        .nth(offset)
        .map(|(byte_index, _)| byte_index)
        .unwrap_or(text.len())
}

/// Safely converts a byte offset into a character offset clamped to UTF-8
/// boundaries.
pub fn byte_to_char_offset(text: &str, byte_offset: usize) -> i32 {
    util::byte_to_char_offset(text, byte_offset)
}

/// Human-facing line and column numbers (both 1-based, columns counted in
/// characters) for a byte offset in `text`.
pub fn line_col_one_based(text: &str, byte_offset: usize) -> (u32, u32) {
    let offset = util::clamp_char_boundary(text, byte_offset.min(text.len()));
    let before = &text[..offset];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1;
    let line_start = before.rfind('\n').map(|index| index + 1).unwrap_or(0);
    let column = before[line_start..].chars().count() as u32 + 1;
    (line, column)
}

/// Plans safe, sorted, non-overlapping highlight spans in character offsets.
/// Whitespace and unclassified ranges are skipped; overlapping ranges are
/// clipped to preserve the earlier span.
pub fn tag_spans(source: &str, ranges: &[HighlightRange]) -> Vec<TagSpan> {
    let mut spans = Vec::new();
    for range in ranges {
        if highlight_tag_name(range.kind).is_none() {
            continue;
        }
        let start_byte = util::clamp_char_boundary(source, range.start.min(source.len()));
        let end_byte = util::clamp_char_boundary(source, range.end.min(source.len()));
        if end_byte <= start_byte {
            continue;
        }
        let start_char = byte_to_char_offset(source, start_byte);
        let end_char = byte_to_char_offset(source, end_byte);
        if end_char > start_char {
            spans.push(TagSpan {
                start_char,
                end_char,
                kind: range.kind,
            });
        }
    }
    spans.sort_by(|left, right| {
        left.start_char
            .cmp(&right.start_char)
            .then(right.end_char.cmp(&left.end_char))
    });
    let mut planned = Vec::new();
    let mut cursor = 0;
    for span in spans {
        let start = span.start_char.max(cursor);
        if span.end_char <= start {
            continue;
        }
        planned.push(TagSpan {
            start_char: start,
            end_char: span.end_char,
            kind: span.kind,
        });
        cursor = span.end_char;
    }
    planned
}

pub fn normalized_severity(severity: &str) -> &'static str {
    match severity.trim().to_ascii_lowercase().as_str() {
        "error" => "error",
        "warning" | "warn" => "warning",
        "hint" => "hint",
        _ => "info",
    }
}

pub fn diagnostic_tag_name(severity: &str) -> &'static str {
    match normalized_severity(severity) {
        "error" => "nve-diag-error",
        "warning" => "nve-diag-warning",
        "hint" => "nve-diag-hint",
        _ => "nve-diag-info",
    }
}

pub fn diagnostic_background(severity: &str) -> &'static str {
    match normalized_severity(severity) {
        "error" => "#4a2328",
        "warning" => "#46391f",
        "hint" => "#2a3440",
        _ => "#1f3445",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagTagSpan {
    pub start_char: i32,
    pub end_char: i32,
    pub severity: String,
}

/// Plans non-overlapping diagnostic spans clamped to safe character offsets.
pub fn diag_tag_spans(source: &str, diagnostics: &[NixdDiagnostic]) -> Vec<DiagTagSpan> {
    let mut spans = Vec::new();
    for diagnostic in diagnostics {
        let start_byte = util::clamp_char_boundary(source, diagnostic.start.min(source.len()));
        let end_byte = util::clamp_char_boundary(source, diagnostic.end.min(source.len()));
        if end_byte <= start_byte {
            continue;
        }
        let start_char = byte_to_char_offset(source, start_byte);
        let end_char = byte_to_char_offset(source, end_byte);
        if end_char > start_char {
            spans.push(DiagTagSpan {
                start_char,
                end_char,
                severity: normalized_severity(&diagnostic.severity).to_string(),
            });
        }
    }
    spans.sort_by(|left, right| {
        left.start_char
            .cmp(&right.start_char)
            .then(right.end_char.cmp(&left.end_char))
    });
    let mut planned = Vec::new();
    let mut cursor = 0;
    for span in spans {
        let start = span.start_char.max(cursor);
        if span.end_char <= start {
            continue;
        }
        planned.push(DiagTagSpan {
            start_char: start,
            end_char: span.end_char,
            severity: span.severity,
        });
        cursor = span.end_char;
    }
    planned
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionSlot {
    pub start_byte: usize,
    pub end_byte: usize,
    pub cursor_byte: usize,
    pub original: String,
}

fn is_slot_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '\'' | '.')
}

/// Finds the word or attribute-path token around the cursor that a completion
/// suggestion would replace.
pub fn completion_slot(text: &str, cursor_byte: usize) -> CompletionSlot {
    let cursor = util::clamp_char_boundary(text, cursor_byte.min(text.len()));
    let mut start = cursor;
    for (index, ch) in text[..cursor].char_indices().rev() {
        if is_slot_char(ch) {
            start = index;
        } else {
            break;
        }
    }
    let mut end = cursor;
    for (offset, ch) in text[cursor..].char_indices() {
        if is_slot_char(ch) {
            end = cursor + offset + ch.len_utf8();
        } else {
            break;
        }
    }
    CompletionSlot {
        start_byte: start,
        end_byte: end,
        cursor_byte: cursor,
        original: text[start..end].to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionEdit {
    pub text: String,
    pub cursor_byte: usize,
}

pub fn completion_can_replace(text: &str, slot: &CompletionSlot) -> bool {
    slot.start_byte <= slot.end_byte
        && slot.end_byte <= text.len()
        && slot.cursor_byte <= text.len()
        && text.is_char_boundary(slot.start_byte)
        && text.is_char_boundary(slot.end_byte)
        && text.is_char_boundary(slot.cursor_byte)
        && &text[slot.start_byte..slot.end_byte] == slot.original
}

/// Replaces the captured completion slot with `value`.
pub fn completion_replace(text: &str, slot: &CompletionSlot, value: &str) -> CompletionEdit {
    if !completion_can_replace(text, slot) {
        return CompletionEdit {
            text: text.to_string(),
            cursor_byte: util::clamp_char_boundary(text, slot.cursor_byte.min(text.len())),
        };
    }
    let mut new_text = String::with_capacity(text.len() + value.len());
    new_text.push_str(&text[..slot.start_byte]);
    new_text.push_str(value);
    new_text.push_str(&text[slot.end_byte..]);
    CompletionEdit {
        text: new_text,
        cursor_byte: slot.start_byte + value.len(),
    }
}

/// Inserts `value` at the cursor byte offset without replacing existing text.
pub fn completion_insert(text: &str, cursor_byte: usize, value: &str) -> CompletionEdit {
    let cursor = util::clamp_char_boundary(text, cursor_byte.min(text.len()));
    let mut new_text = String::with_capacity(text.len() + value.len());
    new_text.push_str(&text[..cursor]);
    new_text.push_str(value);
    new_text.push_str(&text[cursor..]);
    CompletionEdit {
        text: new_text,
        cursor_byte: cursor + value.len(),
    }
}

pub fn completion_line_preview(text: &str, cursor_byte: usize) -> String {
    let cursor = util::clamp_char_boundary(text, cursor_byte.min(text.len()));
    let line_start = text[..cursor]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let line_end = text[cursor..]
        .find('\n')
        .map(|offset| cursor + offset)
        .unwrap_or(text.len());
    let line = &text[line_start..line_end];
    let rel = cursor.saturating_sub(line_start);
    let clean = line.trim();
    if clean.is_empty() {
        return "(empty line)".to_string();
    }
    let _ = rel;
    let chars: Vec<char> = clean.chars().collect();
    if chars.len() <= 100 {
        clean.to_string()
    } else {
        let prefix: String = chars.iter().take(96).collect();
        format!("{prefix}...")
    }
}

/// Returns the insertion text for a choice when it is usable.
pub fn suggestion_text(choice: &Choice) -> &str {
    if choice.value.is_empty() {
        &choice.label
    } else {
        &choice.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_and_char_mapping_is_utf8_safe() {
        let text = "αβ\nx";
        assert_eq!(char_to_byte_offset(text, 0), 0);
        assert_eq!(char_to_byte_offset(text, 1), 2);
        assert_eq!(char_to_byte_offset(text, 2), 4);
        assert_eq!(char_to_byte_offset(text, 3), 5);
        assert_eq!(char_to_byte_offset(text, 99), text.len());
        assert_eq!(char_to_byte_offset(text, -3), 0);
        assert_eq!(byte_to_char_offset(text, 0), 0);
        assert_eq!(byte_to_char_offset(text, 2), 1);
        // Mid-character byte offsets clamp down to a valid boundary.
        assert_eq!(byte_to_char_offset(text, 1), 0);
        assert_eq!(byte_to_char_offset(text, 3), 1);
        assert_eq!(byte_to_char_offset(text, text.len()), 4);
        assert_eq!(byte_to_char_offset(text, 999), 4);
    }

    #[test]
    fn diagnostic_line_and_column_are_one_based() {
        let source = "{\n  héllo = 1;\n  x = 2;\n}\n";
        let hello = source.find("héllo").unwrap();
        assert_eq!(line_col_one_based(source, hello), (2, 3));
        let e_acute = source.find('é').unwrap();
        assert_eq!(line_col_one_based(source, e_acute), (2, 4));
        // Byte offset inside the two-byte 'é' clamps to the character start.
        assert_eq!(line_col_one_based(source, e_acute + 1), (2, 4));
        let x = source.find("x = 2").unwrap();
        assert_eq!(line_col_one_based(source, x), (3, 3));
        assert_eq!(line_col_one_based(source, 0), (1, 1));
        assert_eq!(line_col_one_based(source, source.len()), (5, 1));
    }

    #[test]
    fn highlight_tag_planning_is_sorted_non_overlapping_and_skips_trivia() {
        let source = "let x = \"hé\"; in x";
        let ranges = vec![
            HighlightRange::new(0, 3, HighlightKind::Keyword),
            HighlightRange::new(3, 4, HighlightKind::Whitespace),
            HighlightRange::new(4, 5, HighlightKind::Identifier),
            HighlightRange::new(8, 10, HighlightKind::String),
            HighlightRange::new(9, 12, HighlightKind::String),
            HighlightRange::new(12, 40, HighlightKind::Other),
            HighlightRange::new(14, 16, HighlightKind::Keyword),
            HighlightRange::new(10, 11, HighlightKind::StringEscape),
        ];
        let spans = tag_spans(source, &ranges);
        assert!(!spans.is_empty());
        let char_count = source.chars().count() as i32;
        let mut last_end = 0;
        for span in &spans {
            assert!(span.start_char >= last_end);
            assert!(span.end_char > span.start_char);
            assert!(span.end_char <= char_count);
            assert!(highlight_tag_name(span.kind).is_some());
            last_end = span.end_char;
        }
        // The string range covering the two-byte 'é' was converted by chars.
        assert!(spans.iter().any(|span| span.kind == HighlightKind::String));
        assert!(spans
            .iter()
            .all(|span| span.kind != HighlightKind::Whitespace));
        assert!(spans.iter().all(|span| span.kind != HighlightKind::Other));
    }

    #[test]
    fn all_highlight_kinds_except_trivia_have_names_and_styles() {
        let kinds = [
            HighlightKind::Comment,
            HighlightKind::String,
            HighlightKind::StringEscape,
            HighlightKind::Path,
            HighlightKind::Uri,
            HighlightKind::Number,
            HighlightKind::Keyword,
            HighlightKind::Constant,
            HighlightKind::Identifier,
            HighlightKind::Attribute,
            HighlightKind::Operator,
            HighlightKind::Punctuation,
            HighlightKind::Interpolation,
        ];
        for kind in kinds {
            assert!(highlight_tag_name(kind).is_some());
            assert!(highlight_style(kind).is_some());
        }
        assert!(highlight_tag_name(HighlightKind::Whitespace).is_none());
        assert!(highlight_style(HighlightKind::Other).is_none());
        assert_eq!(highlight_tag_names().len(), 13);
    }

    #[test]
    fn real_nix_highlight_ranges_plan_without_overlap() {
        let source = "{\n  # comment\n  a = 1;\n  b = \"str ${a}\";\n}\n";
        let ranges = nve_syntax::highlight_ranges(source);
        assert!(!ranges.is_empty());
        let spans = tag_spans(source, &ranges);
        assert!(!spans.is_empty());
        let chars = source.chars().count() as i32;
        let mut cursor = 0;
        for span in &spans {
            assert!(span.start_char >= cursor);
            assert!(span.end_char > span.start_char);
            assert!(span.end_char <= chars);
            cursor = span.end_char;
        }
    }

    #[test]
    fn diagnostic_tag_spans_clamp_and_do_not_overlap() {
        let source = "αβγ\nabcdef";
        let diagnostics = vec![
            NixdDiagnostic {
                start: 2,
                end: 999,
                severity: "error".into(),
                message: "bad".into(),
                source: Some("nixd".into()),
            },
            NixdDiagnostic {
                start: 1,
                end: 4,
                severity: "warning".into(),
                message: "warn".into(),
                source: None,
            },
            NixdDiagnostic {
                start: 10,
                end: 5,
                severity: "info".into(),
                message: "ignored".into(),
                source: None,
            },
        ];
        let spans = diag_tag_spans(source, &diagnostics);
        assert_eq!(spans.len(), 2);
        let char_count = source.chars().count() as i32;
        assert_eq!(spans[0].start_char, 0);
        assert_eq!(spans[0].end_char, 2);
        assert_eq!(spans[0].severity, "warning");
        assert_eq!(spans[1].start_char, 2);
        assert_eq!(spans[1].end_char, char_count);
        assert_eq!(spans[1].severity, "error");
        assert!(spans[0].end_char <= spans[1].start_char);
        assert_eq!(diagnostic_tag_name("WARNING"), "nve-diag-warning");
        assert_eq!(diagnostic_tag_name("information"), "nve-diag-info");
        assert_eq!(diagnostic_tag_name("hint"), "nve-diag-hint");
        assert_ne!(
            diagnostic_background("error"),
            diagnostic_background("warning")
        );
    }

    #[test]
    fn completion_slot_finds_dotted_and_unicode_tokens() {
        let text = "let name = 1; in name";
        let cursor = text.len();
        let slot = completion_slot(text, cursor);
        assert_eq!(slot.original, "name");
        assert_eq!(&text[slot.start_byte..slot.end_byte], "name");
        assert_eq!(slot.cursor_byte, cursor);

        let text = "config.programs.ni";
        let slot = completion_slot(text, text.len());
        assert_eq!(slot.original, "config.programs.ni");
        assert_eq!(slot.start_byte, 0);
        assert_eq!(slot.end_byte, text.len());

        let text = "let café = 1; in café";
        let cursor = text.len();
        let slot = completion_slot(text, cursor);
        assert_eq!(slot.original, "café");
        assert!(text.is_char_boundary(slot.start_byte));
        assert!(text.is_char_boundary(slot.end_byte));
    }

    #[test]
    fn completion_insert_replace_and_validation() {
        let text = "let na = 1; in na";
        let cursor = text.find("na").unwrap() + 2;
        let slot = completion_slot(text, cursor);
        assert_eq!(slot.original, "na");
        let replaced = completion_replace(text, &slot, "name");
        assert_eq!(replaced.text, "let name = 1; in na");
        assert_eq!(replaced.cursor_byte, slot.start_byte + 4);
        let inserted = completion_insert(text, cursor, "me");
        assert_eq!(inserted.text, "let name = 1; in na");
        assert_eq!(inserted.cursor_byte, cursor + 2);

        // Multi-byte prefix keeps byte offsets consistent.
        let text = "αβ config.old";
        let cursor = text.len();
        let slot = completion_slot(text, cursor);
        assert_eq!(slot.original, "config.old");
        let replaced = completion_replace(text, &slot, "config.new");
        assert_eq!(replaced.text, "αβ config.new");
        assert!(replaced.text.is_char_boundary(replaced.cursor_byte));

        // Validation fails after the underlying token changes.
        assert!(completion_can_replace(text, &slot));
        let changed = "αβ config.changed";
        assert!(!completion_can_replace(changed, &slot));
        let fallback = completion_replace(changed, &slot, "new");
        assert_eq!(fallback.text, changed);
        assert!(fallback.cursor_byte <= changed.len());

        let edit = completion_insert("ab", 1, "X");
        assert_eq!(edit.text, "aXb");
        assert_eq!(edit.cursor_byte, 2);
        let choice = Choice {
            label: "name".into(),
            value: String::new(),
            ..Default::default()
        };
        assert_eq!(suggestion_text(&choice), "name");
        assert_eq!(
            completion_line_preview("let x = 1;\nlet y = 2;", 20),
            "let y = 2;"
        );
    }
}
