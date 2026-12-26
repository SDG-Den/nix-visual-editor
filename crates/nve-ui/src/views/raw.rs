use super::{
    append_diagnostics, badge, card, clear_container, section_heading, selectable_mono, text_label,
};
use crate::app::{refresh_all, set_status, UiRef};
use crate::dialogs;
use crate::raw_support::{
    self, char_to_byte_offset, completion_can_replace, completion_insert, completion_line_preview,
    completion_replace, completion_slot, diag_tag_spans, diagnostic_tag_name, highlight_style,
    highlight_tag_name, highlight_tag_names, line_col_one_based, suggestion_text, tag_spans,
    DIAGNOSTIC_TAG_NAMES,
};
use crate::state::{
    lock_nixd, RawCompletionContext, RawNixdError, RawNixdMsg, RawNixdResult, Shared,
};
use crate::util;
use gtk::prelude::*;
use gtk::Orientation;
use nve_model::Choice;
use nve_tooling::NixdDiagnostic;
use std::sync::mpsc;

fn ensure_text_tags(buffer: &gtk::TextBuffer) {
    let table = buffer.tag_table();
    for kind in [
        nve_syntax::HighlightKind::Comment,
        nve_syntax::HighlightKind::String,
        nve_syntax::HighlightKind::StringEscape,
        nve_syntax::HighlightKind::Path,
        nve_syntax::HighlightKind::Uri,
        nve_syntax::HighlightKind::Number,
        nve_syntax::HighlightKind::Keyword,
        nve_syntax::HighlightKind::Constant,
        nve_syntax::HighlightKind::Identifier,
        nve_syntax::HighlightKind::Attribute,
        nve_syntax::HighlightKind::Operator,
        nve_syntax::HighlightKind::Punctuation,
        nve_syntax::HighlightKind::Interpolation,
    ] {
        let (Some(name), Some(style)) = (highlight_tag_name(kind), highlight_style(kind)) else {
            continue;
        };
        if table.lookup(name).is_some() {
            continue;
        }
        let tag = gtk::TextTag::new(Some(name));
        tag.set_foreground(Some(style.foreground));
        if style.italic {
            tag.set_style(gtk::pango::Style::Italic);
        }
        if style.bold {
            tag.set_weight(700);
        }
        if style.underline {
            tag.set_underline(gtk::pango::Underline::Single);
        }
        table.add(&tag);
    }
    for severity in ["error", "warning", "info", "hint"] {
        let name = diagnostic_tag_name(severity);
        if table.lookup(name).is_some() {
            continue;
        }
        let tag = gtk::TextTag::new(Some(name));
        tag.set_background(Some(raw_support::diagnostic_background(severity)));
        tag.set_underline(match severity {
            "error" => gtk::pango::Underline::Error,
            "warning" => gtk::pango::Underline::Single,
            _ => gtk::pango::Underline::Low,
        });
        table.add(&tag);
    }
}

fn clear_tag_names(buffer: &gtk::TextBuffer, names: &[&str]) {
    let start = buffer.start_iter();
    let end = buffer.end_iter();
    for name in names {
        buffer.remove_tag_by_name(name, &start, &end);
    }
}

pub fn apply_syntax_tags(buffer: &gtk::TextBuffer, source: &str) {
    ensure_text_tags(buffer);
    let names = highlight_tag_names();
    clear_tag_names(buffer, &names);
    let ranges = nve_syntax::highlight_ranges(source);
    let spans = tag_spans(source, &ranges);
    let char_count = buffer.char_count();
    for span in spans {
        let start = span.start_char.min(char_count);
        let end = span.end_char.min(char_count);
        if end <= start {
            continue;
        }
        if let Some(name) = highlight_tag_name(span.kind) {
            buffer.apply_tag_by_name(
                name,
                &buffer.iter_at_offset(start),
                &buffer.iter_at_offset(end),
            );
        }
    }
}

pub fn clear_diagnostic_tags(buffer: &gtk::TextBuffer) {
    clear_tag_names(buffer, &DIAGNOSTIC_TAG_NAMES);
}

pub fn apply_diagnostic_tags(
    buffer: &gtk::TextBuffer,
    source: &str,
    diagnostics: &[NixdDiagnostic],
) {
    ensure_text_tags(buffer);
    clear_diagnostic_tags(buffer);
    let spans = diag_tag_spans(source, diagnostics);
    let char_count = buffer.char_count();
    for span in spans {
        let start = span.start_char.min(char_count);
        let end = span.end_char.min(char_count);
        if end <= start {
            continue;
        }
        buffer.apply_tag_by_name(
            diagnostic_tag_name(&span.severity),
            &buffer.iter_at_offset(start),
            &buffer.iter_at_offset(end),
        );
    }
}

fn apply_current_diag_tags(shared: &Shared, buffer: &gtk::TextBuffer, source: &str) {
    let result = shared.borrow().raw_diag_result.clone();
    match result {
        Some(Ok(diagnostics)) => apply_diagnostic_tags(buffer, source, &diagnostics),
        _ => clear_diagnostic_tags(buffer),
    }
}

fn side_text(text: &str, classes: &[&str]) -> gtk::Label {
    let label = text_label(text, classes);
    label.set_max_width_chars(34);
    label.set_selectable(true);
    label
}

fn side_caption(text: &str) -> gtk::Label {
    let label = side_text(text, &["caption", "dim-label"]);
    label.set_selectable(false);
    label
}

fn busy_row(message: &str) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 6);
    let spinner = gtk::Spinner::new();
    spinner.start();
    row.append(&spinner);
    row.append(&side_caption(message));
    row
}

fn state_error_label(error: &RawNixdError) -> gtk::Label {
    let class = if error.state == "unavailable" {
        "nve-warning"
    } else {
        "nve-error"
    };
    side_text(
        &format!("Status: {} - {}", error.state_label(), error.message),
        &[class],
    )
}

/// Synchronizes the persistent Raw text view with the current model, syntax
/// highlighting, parse diagnostics, nixd diagnostics, completion, and hover.
pub fn sync(shared: &Shared, ui: &UiRef) {
    let (
        model,
        selected_id,
        selected_mut,
        raw_diag_busy,
        raw_diag_result,
        raw_completion_busy,
        raw_completion_result,
        raw_completion_context,
        raw_hover_busy,
        raw_hover_result,
    ) = {
        let state = shared.borrow();
        (
            state.model.clone(),
            state.selected_id.clone(),
            state.selected_node().cloned(),
            state.raw_diag_busy,
            state.raw_diag_result.clone(),
            state.raw_completion_busy,
            state.raw_completion_result.clone(),
            state.raw_completion_context.clone(),
            state.raw_hover_busy,
            state.raw_hover_result.clone(),
        )
    };
    clear_container(&ui.raw_diag_box);
    let Some(model) = model else {
        {
            let mut state = shared.borrow_mut();
            state.raw_loaded_file = None;
            state.raw_loaded_hash = None;
            state.raw_last_reveal = None;
        }
        let buffer = ui.raw_text_view.buffer();
        buffer.set_text("");
        clear_diagnostic_tags(&buffer);
        ui.raw_apply_btn.set_sensitive(false);
        ui.raw_diag_btn.set_sensitive(false);
        ui.raw_complete_btn.set_sensitive(false);
        ui.raw_hover_btn.set_sensitive(false);
        ui.raw_span_label.set_text("No file loaded");
        ui.raw_info_label.set_text("");
        ui.raw_diag_box.append(&side_caption("No file loaded."));
        return;
    };

    let cache_matches = {
        let state = shared.borrow();
        state.raw_loaded_hash.as_deref() == Some(model.hash.as_str())
            && state.raw_loaded_file.as_deref() == Some(model.file.as_str())
    };
    let buffer = ui.raw_text_view.buffer();
    if !cache_matches {
        buffer.set_text(&model.source);
        let mut state = shared.borrow_mut();
        state.raw_loaded_hash = Some(model.hash.clone());
        state.raw_loaded_file = Some(model.file.clone());
        state.raw_last_reveal = None;
        apply_syntax_tags(&buffer, &model.source);
    }
    let buffer_text = buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), false)
        .to_string();
    let buffer_modified = buffer_text != model.source;

    let any_busy = raw_diag_busy || raw_completion_busy || raw_hover_busy;
    ui.raw_apply_btn.set_sensitive(true);
    ui.raw_diag_btn.set_sensitive(!any_busy);
    ui.raw_complete_btn.set_sensitive(!any_busy);
    ui.raw_hover_btn.set_sensitive(!any_busy);
    ui.raw_info_label.set_text(&format!(
        "{} | exact source bytes: {} | hash: {}{}",
        model.file,
        model.source.len(),
        model.hash,
        if buffer_modified {
            " | raw buffer modified"
        } else {
            ""
        }
    ));

    match &raw_diag_result {
        Some(Ok(diagnostics)) => apply_diagnostic_tags(&buffer, &buffer_text, diagnostics),
        _ => clear_diagnostic_tags(&buffer),
    }

    render_parse_diagnostics(ui, &model);
    render_nixd_diagnostics(
        ui,
        &model.source,
        raw_diag_busy,
        &raw_diag_result,
        buffer_modified,
    );
    render_nixd_completion(
        shared,
        ui,
        &model.source,
        raw_completion_busy,
        &raw_completion_result,
        &raw_completion_context,
        buffer_modified,
    );
    render_nixd_hover(ui, raw_hover_busy, &raw_hover_result);

    match selected_mut {
        Some(node) => {
            let span = node.span;
            let (line, col) = util::line_col(&model.source, span.start);
            let slice = util::slice_span(&model.source, span);
            ui.raw_span_label.set_text(&format!(
                "Selected {} - span {}..{} ({} bytes) at line {}, col {}",
                util::field_label(&node),
                span.start,
                span.end,
                slice.len(),
                line,
                col
            ));
            let reveal_key = (format!("{}:{}", model.file, node.id), model.hash.clone());
            let should_reveal = {
                let state = shared.borrow();
                state.raw_last_reveal.as_ref() != Some(&reveal_key)
            };
            if should_reveal && span.end >= span.start && span.end <= model.source.len() {
                let start_char = util::byte_to_char_offset(&model.source, span.start);
                let end_char = util::byte_to_char_offset(&model.source, span.end);
                let mut start_iter = buffer.iter_at_offset(start_char);
                let end_iter = buffer.iter_at_offset(end_char);
                buffer.select_range(&start_iter, &end_iter);
                let _ = ui
                    .raw_text_view
                    .scroll_to_iter(&mut start_iter, 0.1, true, 0.0, 0.2);
                let mut state = shared.borrow_mut();
                state.raw_last_reveal = Some(reveal_key);
            }
            let _ = selected_id;
        }
        None => {
            ui.raw_span_label
                .set_text("No node selected; showing full source.");
        }
    }
}

fn render_parse_diagnostics(ui: &UiRef, model: &nve_model::DocumentModel) {
    let section = gtk::Box::new(Orientation::Vertical, 3);
    section.append(&section_heading("Parse diagnostics"));
    if model.diagnostics.is_empty() {
        section.append(&side_caption("No parse diagnostics."));
    } else {
        section.append(&side_caption(&format!(
            "{} parse diagnostic(s)",
            model.diagnostics.len()
        )));
        append_diagnostics(&section, &model.diagnostics);
    }
    ui.raw_diag_box.append(&section);
}

fn render_nixd_diagnostics(
    ui: &UiRef,
    source: &str,
    busy: bool,
    result: &Option<RawNixdResult<Vec<NixdDiagnostic>>>,
    buffer_modified: bool,
) {
    let section = gtk::Box::new(Orientation::Vertical, 3);
    section.add_css_class("nve-raw-nixd-diags");
    section.append(&section_heading("Nixd diagnostics"));
    if busy {
        section.append(&busy_row(
            "Status: loading - requesting nixd diagnostics...",
        ));
    } else {
        match result {
            None => {
                section.append(&side_caption(
                    "Status: idle - not requested. Use Nixd diagnostics to query explicitly.",
                ));
            }
            Some(Ok(diagnostics)) => {
                section.append(&side_caption(&format!(
                    "Status: ready - {} diagnostic(s)",
                    diagnostics.len()
                )));
                if buffer_modified {
                    section.append(&side_caption(
                        "Raw buffer has unsaved changes; line/column positions refer to the saved file source.",
                    ));
                }
                if diagnostics.is_empty() {
                    section.append(&side_caption("No nixd diagnostics."));
                }
                for diagnostic in diagnostics {
                    let (line, col) = line_col_one_based(source, diagnostic.start);
                    let row = gtk::Box::new(Orientation::Vertical, 2);
                    row.add_css_class("nve-diagnostic");
                    let header = gtk::Box::new(Orientation::Horizontal, 5);
                    let severity = raw_support::normalized_severity(&diagnostic.severity);
                    let sev_class = match severity {
                        "error" => "nve-error",
                        "warning" => "nve-warning",
                        _ => "dim-label",
                    };
                    header.append(&badge(severity, Some(sev_class)));
                    let mut position = format!("line {line}, col {col}");
                    if let Some(diag_source) =
                        diagnostic.source.as_ref().filter(|value| !value.is_empty())
                    {
                        position.push_str(&format!(" | source: {diag_source}"));
                    }
                    header.append(&side_caption(&position));
                    row.append(&header);
                    let message = side_text(&diagnostic.message, &[]);
                    message.set_selectable(true);
                    row.append(&message);
                    section.append(&row);
                }
            }
            Some(Err(error)) => {
                section.append(&state_error_label(error));
            }
        }
    }
    ui.raw_diag_box.append(&section);
}

fn render_nixd_completion(
    shared: &Shared,
    ui: &UiRef,
    _source: &str,
    busy: bool,
    result: &Option<RawNixdResult<Vec<Choice>>>,
    context: &Option<RawCompletionContext>,
    buffer_modified: bool,
) {
    let section = gtk::Box::new(Orientation::Vertical, 3);
    section.add_css_class("nve-raw-nixd-completion");
    section.append(&section_heading("Completion"));
    if busy {
        section.append(&busy_row("Status: loading - requesting completion..."));
    } else {
        match result {
            None => {
                section.append(&side_caption(
                    "Status: idle - place the cursor in Raw text and use Complete at cursor.",
                ));
            }
            Some(Err(error)) => {
                section.append(&state_error_label(error));
            }
            Some(Ok(choices)) => {
                section.append(&side_caption(&format!(
                    "Status: ready - {} choice(s)",
                    choices.len()
                )));
                if let Some(context) = context {
                    section.append(&side_caption(&format!(
                        "Cursor byte {} | current slot `{}` (bytes {}..{})",
                        context.slot.cursor_byte,
                        context.slot.original,
                        context.slot.start_byte,
                        context.slot.end_byte
                    )));
                }
                if buffer_modified {
                    section.append(&side_caption(
                        "Raw buffer has unsaved changes; nixd used the saved file source.",
                    ));
                }
                if choices.is_empty() {
                    section.append(&side_caption("No completion choices returned."));
                }
                for choice in choices {
                    let button = gtk::Button::new();
                    button.add_css_class("flat");
                    button.set_hexpand(true);
                    button.set_tooltip_text(Some("Preview and apply this completion suggestion"));
                    let content = gtk::Box::new(Orientation::Vertical, 1);
                    content.set_hexpand(true);
                    let choice_label = side_text(&choice.label, &["heading"]);
                    choice_label.set_selectable(false);
                    content.append(&choice_label);
                    if let Some(detail) = choice.detail.as_ref().filter(|value| !value.is_empty()) {
                        content.append(&side_caption(detail));
                    }
                    let mut meta = Vec::new();
                    if let Some(source) = choice.source.as_ref().filter(|value| !value.is_empty()) {
                        meta.push(format!("source: {source}"));
                    }
                    if let Some(state) = choice.state.as_ref().filter(|value| !value.is_empty()) {
                        meta.push(format!("state: {state}"));
                    }
                    if let Some(version) = choice.version.as_ref().filter(|value| !value.is_empty())
                    {
                        meta.push(format!("version: {version}"));
                    }
                    if !meta.is_empty() {
                        content.append(&side_caption(&meta.join(" | ")));
                    }
                    button.set_child(Some(&content));
                    let shared = shared.clone();
                    let ui = ui.clone();
                    let choice = choice.clone();
                    let context = context.clone();
                    button.connect_clicked(move |_| {
                        open_completion_confirm(&shared, &ui, choice.clone(), context.clone());
                    });
                    section.append(&button);
                }
            }
        }
    }
    ui.raw_diag_box.append(&section);
}

fn render_nixd_hover(ui: &UiRef, busy: bool, result: &Option<RawNixdResult<Option<String>>>) {
    let section = gtk::Box::new(Orientation::Vertical, 3);
    section.add_css_class("nve-raw-nixd-hover");
    section.append(&section_heading("Hover"));
    if busy {
        section.append(&busy_row("Status: loading - requesting hover..."));
    } else {
        match result {
            None => {
                section.append(&side_caption(
                    "Status: idle - place the cursor in Raw text and use Hover at cursor.",
                ));
            }
            Some(Err(error)) => {
                section.append(&state_error_label(error));
            }
            Some(Ok(None)) => {
                section.append(&side_caption("Status: ready - No hover information."));
            }
            Some(Ok(Some(text))) => {
                section.append(&side_caption("Status: ready"));
                let card = card();
                card.add_css_class("nve-hover-card");
                let label = selectable_mono(&util::truncate_output(text, 6000), &[]);
                label.set_max_width_chars(34);
                label.set_selectable(true);
                card.append(&label);
                section.append(&card);
            }
        }
    }
    ui.raw_diag_box.append(&section);
}

fn open_completion_confirm(
    shared: &Shared,
    ui: &UiRef,
    choice: Choice,
    context: Option<RawCompletionContext>,
) {
    let Some(context) = context else {
        set_status(
            shared,
            ui,
            "Run Complete at cursor before choosing a suggestion.",
        );
        return;
    };
    let (current_file, current_hash) = {
        let state = shared.borrow();
        (
            state.current_file.clone(),
            state.model.as_ref().map(|model| model.hash.clone()),
        )
    };
    if current_file.as_deref() != Some(context.file.as_str())
        || current_hash.as_deref() != Some(context.base_hash.as_str())
    {
        set_status(
            shared,
            ui,
            "This completion result is stale; run Complete at cursor again.",
        );
        return;
    }
    let value = suggestion_text(&choice).to_string();
    if value.is_empty() {
        set_status(
            shared,
            ui,
            "This completion suggestion has no insertion text.",
        );
        return;
    }
    let buffer = ui.raw_text_view.buffer();
    let text = buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), false)
        .to_string();
    let can_replace = completion_can_replace(&text, &context.slot);

    let mut lines = vec![format!("Suggestion: {} -> {}", choice.label, value)];
    if let Some(detail) = choice.detail.as_ref().filter(|value| !value.is_empty()) {
        lines.push(format!("Detail: {detail}"));
    }
    if let Some(source) = choice.source.as_ref().filter(|value| !value.is_empty()) {
        lines.push(format!("Source: {source}"));
    }
    if let Some(state) = choice.state.as_ref().filter(|value| !value.is_empty()) {
        lines.push(format!("State: {state}"));
    }
    if can_replace {
        let preview = completion_replace(&text, &context.slot, &value);
        lines.push(format!(
            "Replace current word/slot `{}` (bytes {}..{}).",
            context.slot.original, context.slot.start_byte, context.slot.end_byte
        ));
        lines.push(format!(
            "Result line: {}",
            completion_line_preview(&preview.text, preview.cursor_byte)
        ));
    } else {
        lines.push(
            "The current word/slot changed since the request; replacement is unavailable and the suggestion will be inserted at the cursor."
                .to_string(),
        );
    }
    let insert_preview = completion_insert(&text, context.slot.cursor_byte, &value);
    lines.push(format!(
        "Insert at cursor byte {}.",
        context.slot.cursor_byte
    ));
    lines.push(format!(
        "Result line: {}",
        completion_line_preview(&insert_preview.text, insert_preview.cursor_byte)
    ));
    let body = lines.join("\n");
    let extra = if can_replace {
        Some((
            "Replace the current word/slot (unchecked inserts the suggestion at the cursor)",
            true,
        ))
    } else {
        None
    };
    let shared_c = shared.clone();
    let ui_c = ui.clone();
    let context_c = context;
    let value_c = value;
    let label_c = choice.label.clone();
    dialogs::confirm_dialog(
        &ui.window,
        "Apply completion suggestion",
        &body,
        "Apply suggestion",
        false,
        extra,
        move |replace_checked| {
            let buffer = ui_c.raw_text_view.buffer();
            let text_now = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string();
            let current_file = shared_c.borrow().current_file.clone();
            if current_file.as_deref() != Some(context_c.file.as_str()) {
                set_status(
                    &shared_c,
                    &ui_c,
                    "Completion result belongs to another file; request completion again.",
                );
                return;
            }
            let edit = if can_replace && replace_checked {
                if !completion_can_replace(&text_now, &context_c.slot) {
                    dialogs::show_message_dialog(
                        &ui_c.window,
                        "Raw buffer changed",
                        "The completion slot changed since the request. Run Complete at cursor again.",
                    );
                    return;
                }
                completion_replace(&text_now, &context_c.slot, &value_c)
            } else {
                completion_insert(&text_now, context_c.slot.cursor_byte, &value_c)
            };
            buffer.set_text(&edit.text);
            let cursor_char = raw_support::byte_to_char_offset(&edit.text, edit.cursor_byte);
            let iter = buffer.iter_at_offset(cursor_char);
            buffer.place_cursor(&iter);
            apply_syntax_tags(&buffer, &edit.text);
            apply_current_diag_tags(&shared_c, &buffer, &edit.text);
            let mut scroll_iter = iter;
            let _ = ui_c
                .raw_text_view
                .scroll_to_iter(&mut scroll_iter, 0.1, true, 0.0, 0.2);
            set_status(
                &shared_c,
                &ui_c,
                &format!("Applied completion suggestion {label_c}; click Apply raw edit to save."),
            );
        },
    );
}

pub fn start_diagnostics(shared: &Shared, ui: &UiRef) {
    let prepared: Result<_, String> = {
        let state = shared.borrow();
        if state.raw_nixd_busy() {
            return;
        }
        match state.model.as_ref() {
            Some(model) if util::is_nix_source(&model.file) => {
                Ok((model.file.clone(), model.hash.clone(), state.nixd.clone()))
            }
            Some(_) => Err("Only .nix files can be queried with nixd.".to_string()),
            None => Err("Load a Nix file before requesting nixd diagnostics.".to_string()),
        }
    };
    let (file, base_hash, service) = match prepared {
        Ok(value) => value,
        Err(message) => {
            set_status(shared, ui, &message);
            return;
        }
    };
    let (tx, rx) = mpsc::channel();
    {
        let mut state = shared.borrow_mut();
        state.raw_diag_busy = true;
        state.raw_diag_result = None;
        state.raw_nixd_rx = Some(rx);
        state.status = format!("Requesting nixd diagnostics for {file}...");
    }
    std::thread::spawn(move || {
        let (result, status) = {
            let mut guard = lock_nixd(&service);
            let result = guard.diagnostics(&file);
            let status = guard.status.clone();
            (result, status)
        };
        let result = result.map_err(|err| RawNixdError::from_status(&status, err));
        let _ = tx.send(RawNixdMsg::Diagnostics {
            file,
            base_hash,
            result,
        });
    });
    refresh_all(shared, ui);
}

pub fn start_completion(shared: &Shared, ui: &UiRef) {
    let prepared: Result<_, String> = {
        let state = shared.borrow();
        if state.raw_nixd_busy() {
            return;
        }
        match state.model.as_ref() {
            Some(model) if util::is_nix_source(&model.file) => {
                let buffer = ui.raw_text_view.buffer();
                let buffer_text = buffer
                    .text(&buffer.start_iter(), &buffer.end_iter(), false)
                    .to_string();
                let cursor_char = buffer.cursor_position();
                let cursor_byte = char_to_byte_offset(&buffer_text, cursor_char);
                let slot = completion_slot(&buffer_text, cursor_byte);
                Ok((
                    model.file.clone(),
                    model.hash.clone(),
                    cursor_byte,
                    slot,
                    state.nixd.clone(),
                ))
            }
            Some(_) => Err("Only .nix files can be queried with nixd.".to_string()),
            None => Err("Load a Nix file before requesting nixd completion.".to_string()),
        }
    };
    let (file, base_hash, cursor_byte, slot, service) = match prepared {
        Ok(value) => value,
        Err(message) => {
            set_status(shared, ui, &message);
            return;
        }
    };
    let (tx, rx) = mpsc::channel();
    {
        let mut state = shared.borrow_mut();
        state.raw_completion_busy = true;
        state.raw_completion_result = None;
        state.raw_completion_context = Some(RawCompletionContext {
            file: file.clone(),
            base_hash: base_hash.clone(),
            slot,
        });
        state.raw_nixd_rx = Some(rx);
        state.status = format!("Requesting nixd completion at byte {cursor_byte}...");
    }
    std::thread::spawn(move || {
        let (result, status) = {
            let mut guard = lock_nixd(&service);
            let result = guard.completion_at_byte_offset(&file, cursor_byte);
            let status = guard.status.clone();
            (result, status)
        };
        let result = result.map_err(|err| RawNixdError::from_status(&status, err));
        let _ = tx.send(RawNixdMsg::Completion {
            file,
            base_hash,
            byte_offset: cursor_byte,
            result,
        });
    });
    refresh_all(shared, ui);
}

pub fn start_hover(shared: &Shared, ui: &UiRef) {
    let prepared: Result<_, String> = {
        let state = shared.borrow();
        if state.raw_nixd_busy() {
            return;
        }
        match state.model.as_ref() {
            Some(model) if util::is_nix_source(&model.file) => {
                let buffer = ui.raw_text_view.buffer();
                let buffer_text = buffer
                    .text(&buffer.start_iter(), &buffer.end_iter(), false)
                    .to_string();
                let cursor_char = buffer.cursor_position();
                let cursor_byte = char_to_byte_offset(&buffer_text, cursor_char);
                Ok((
                    model.file.clone(),
                    model.hash.clone(),
                    cursor_byte,
                    state.nixd.clone(),
                ))
            }
            Some(_) => Err("Only .nix files can be queried with nixd.".to_string()),
            None => Err("Load a Nix file before requesting nixd hover.".to_string()),
        }
    };
    let (file, base_hash, cursor_byte, service) = match prepared {
        Ok(value) => value,
        Err(message) => {
            set_status(shared, ui, &message);
            return;
        }
    };
    let (tx, rx) = mpsc::channel();
    {
        let mut state = shared.borrow_mut();
        state.raw_hover_busy = true;
        state.raw_hover_result = None;
        state.raw_nixd_rx = Some(rx);
        state.status = format!("Requesting nixd hover at byte {cursor_byte}...");
    }
    std::thread::spawn(move || {
        let (result, status) = {
            let mut guard = lock_nixd(&service);
            let result = guard.hover_at_byte_offset(&file, cursor_byte);
            let status = guard.status.clone();
            (result, status)
        };
        let result = result.map_err(|err| RawNixdError::from_status(&status, err));
        let _ = tx.send(RawNixdMsg::Hover {
            file,
            base_hash,
            byte_offset: cursor_byte,
            result,
        });
    });
    refresh_all(shared, ui);
}
