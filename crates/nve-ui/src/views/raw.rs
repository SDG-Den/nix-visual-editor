use super::{append_diagnostics, clear_container, text_label};
use crate::app::UiRef;
use crate::state::Shared;
use crate::util;
use gtk::prelude::*;

/// Synchronizes the persistent Raw text tab with the current model.
/// User edits in the buffer are preserved while the model hash is unchanged.
pub fn sync(shared: &Shared, ui: &UiRef) {
    let (model, selected_id, selected_mut) = {
        let state = shared.borrow();
        (
            state.model.clone(),
            state.selected_id.clone(),
            state.selected_node().cloned(),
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
        ui.raw_text_view.buffer().set_text("");
        ui.raw_apply_btn.set_sensitive(false);
        ui.raw_span_label.set_text("No file loaded");
        ui.raw_info_label.set_text("");
        ui.raw_diag_box
            .append(&text_label("No file loaded.", &["dim-label"]));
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
    }
    ui.raw_apply_btn.set_sensitive(true);
    ui.raw_info_label.set_text(&format!(
        "{} | exact source bytes: {} | hash: {}",
        model.file,
        model.source.len(),
        model.hash
    ));

    if model.diagnostics.is_empty() {
        ui.raw_diag_box
            .append(&text_label("No parse diagnostics.", &["dim-label"]));
    } else {
        ui.raw_diag_box.append(&text_label(
            &format!("Parse diagnostics ({})", model.diagnostics.len()),
            &["heading"],
        ));
        append_diagnostics(&ui.raw_diag_box, &model.diagnostics);
    }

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
