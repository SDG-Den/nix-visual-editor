use crate::app::{finish_edit, UiRef};
use crate::state::Shared;
use crate::util;
use gtk::prelude::*;
use gtk::{glib, Orientation};
use std::cell::RefCell;
use std::rc::Rc;

fn labeled(text: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("caption");
    label.add_css_class("dim-label");
    row.append(&label);
    row.append(widget);
    row
}

fn text_view_in_scroll(text: &str, height: i32) -> (gtk::TextView, gtk::ScrolledWindow) {
    let view = gtk::TextView::new();
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.add_css_class("monospace");
    view.buffer().set_text(text);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_min_content_height(height);
    scrolled.set_hexpand(true);
    scrolled.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scrolled.set_child(Some(&view));
    (view, scrolled)
}

fn error_label() -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("nve-error");
    label.set_visible(false);
    label
}

fn set_error(label: &gtk::Label, message: &str) {
    label.set_text(message);
    label.set_visible(!message.is_empty());
}

fn make_dialog(parent: &impl IsA<gtk::Window>, title: &str, width: i32) -> (gtk::Window, gtk::Box) {
    let dialog = gtk::Window::builder()
        .title(title)
        .modal(true)
        .transient_for(parent)
        .default_width(width)
        .resizable(true)
        .build();
    let content = gtk::Box::new(Orientation::Vertical, 10);
    content.set_margin_top(14);
    content.set_margin_bottom(14);
    content.set_margin_start(14);
    content.set_margin_end(14);
    dialog.set_child(Some(&content));
    (dialog, content)
}

fn button_row(confirm_label: &str, destructive: bool) -> (gtk::Box, gtk::Button, gtk::Button) {
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    row.set_halign(gtk::Align::End);
    row.set_margin_top(6);
    let cancel = gtk::Button::with_label("Cancel");
    let confirm = gtk::Button::with_label(confirm_label);
    if destructive {
        confirm.add_css_class("destructive-action");
    } else {
        confirm.add_css_class("suggested-action");
    }
    row.append(&cancel);
    row.append(&confirm);
    (row, confirm, cancel)
}

pub fn show_message_dialog(parent: &impl IsA<gtk::Window>, heading: &str, body: &str) {
    let (dialog, content) = make_dialog(parent, heading, 480);
    let title = gtk::Label::new(Some(heading));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.add_css_class("title-4");
    content.append(&title);
    let body_label = gtk::Label::new(Some(body));
    body_label.set_xalign(0.0);
    body_label.set_wrap(true);
    body_label.set_selectable(true);
    content.append(&body_label);
    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    let dialog_c = dialog.clone();
    close.connect_clicked(move |_| dialog_c.close());
    content.append(&close);
    dialog.connect_close_request(|_| glib::Propagation::Proceed);
    dialog.present();
}

/// Generic confirmation dialog. `on_confirm` receives the state of the
/// optional extra checkbox (`false` when no checkbox is shown).
pub fn confirm_dialog<F>(
    parent: &impl IsA<gtk::Window>,
    heading: &str,
    body: &str,
    confirm_label: &str,
    destructive: bool,
    extra_check: Option<(&str, bool)>,
    on_confirm: F,
) where
    F: FnOnce(bool) + 'static,
{
    let (dialog, content) = make_dialog(parent, heading, 500);
    let title = gtk::Label::new(Some(heading));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.add_css_class("title-4");
    content.append(&title);
    let body_label = gtk::Label::new(Some(body));
    body_label.set_xalign(0.0);
    body_label.set_wrap(true);
    body_label.set_selectable(true);
    content.append(&body_label);
    let check = extra_check.map(|(label, default)| {
        let check = gtk::CheckButton::with_label(label);
        check.set_active(default);
        content.append(&check);
        check
    });
    let (row, confirm, cancel) = button_row(confirm_label, destructive);
    content.append(&row);
    let dialog_c = dialog.clone();
    cancel.connect_clicked(move |_| dialog_c.close());
    let callback: Rc<RefCell<Option<F>>> = Rc::new(RefCell::new(Some(on_confirm)));
    let dialog_c = dialog.clone();
    confirm.connect_clicked(move |_| {
        let active = check
            .as_ref()
            .map(|check| check.is_active())
            .unwrap_or(false);
        let callback = callback.borrow_mut().take();
        dialog_c.close();
        if let Some(callback) = callback {
            callback(active);
        }
    });
    dialog.present();
}

fn current_file_hash(shared: &Shared) -> Option<(String, String)> {
    let state = shared.borrow();
    let file = state.current_file.clone()?;
    let hash = state.model.as_ref().map(|model| model.hash.clone())?;
    Some((file, hash))
}

pub fn open_field_editor(shared: &Shared, ui: &UiRef, node_id: String) {
    let (node, model, choices) = {
        let state = shared.borrow();
        let Some(model) = state.model.clone() else {
            return;
        };
        let Some(node) = model.node(&node_id).cloned() else {
            return;
        };
        let choices = state.current_choices(&node);
        (node, model, choices)
    };
    let current = util::field_value_text(&model, &node);
    let plan = util::plan_editor(&node.descriptor, &choices, &current);
    let label = util::field_label(&node);
    let (dialog, content) = make_dialog(&ui.window, &format!("Edit {label}"), 580);

    let path_text = node.attr_path.join(".");
    let info_text = if path_text.is_empty() || path_text == label {
        label.clone()
    } else {
        format!("{label} ({path_text})")
    };
    let info = gtk::Label::new(Some(&info_text));
    info.set_xalign(0.0);
    info.set_wrap(true);
    info.add_css_class("heading");
    content.append(&info);

    let current_label = gtk::Label::new(Some(&format!(
        "Will replace: {}",
        util::truncate_output(current.trim(), 400)
    )));
    current_label.set_xalign(0.0);
    current_label.set_wrap(true);
    current_label.set_selectable(true);
    current_label.add_css_class("monospace");
    current_label.add_css_class("dim-label");
    content.append(&current_label);

    let preview_label = gtk::Label::new(None);
    preview_label.set_xalign(0.0);
    preview_label.set_wrap(true);
    preview_label.set_selectable(true);
    preview_label.add_css_class("monospace");

    let getter: Rc<dyn Fn() -> String>;

    match plan.kind {
        util::EditorKind::ClosedEnum | util::EditorKind::Bool => {
            let display_labels: Vec<String> =
                plan.choices.iter().map(util::choice_display).collect();
            let label_refs: Vec<&str> = display_labels.iter().map(String::as_str).collect();
            let combo = gtk::DropDown::from_strings(&label_refs);
            if !plan.choices.is_empty() {
                combo.set_selected(plan.current_choice_index.unwrap_or(0) as u32);
            }
            content.append(&labeled("Select a known value", &combo));

            let raw_check = if plan.allow_raw {
                let check = gtk::CheckButton::with_label("Use raw expression (fallback)");
                check.set_active(plan.start_in_raw);
                let entry = gtk::Entry::new();
                entry.set_text(&current);
                entry.set_sensitive(plan.start_in_raw);
                let check_for_entry = check.clone();
                let entry_for_check = entry.clone();
                check.connect_toggled(move |_| {
                    entry_for_check.set_sensitive(check_for_entry.is_active());
                });
                content.append(&check);
                content.append(&labeled("Raw expression", &entry));
                Some((check, entry))
            } else {
                None
            };

            getter = {
                let combo = combo.clone();
                let raw_check = raw_check.clone();
                let fallback = current.clone();
                let choice_values: Vec<String> = plan
                    .choices
                    .iter()
                    .map(|choice| choice.value.clone())
                    .collect();
                Rc::new(move || {
                    if let Some((check, entry)) = &raw_check {
                        if check.is_active() {
                            return entry.text().to_string();
                        }
                    }
                    choice_values
                        .get(combo.selected() as usize)
                        .cloned()
                        .unwrap_or_else(|| fallback.clone())
                })
            };

            let preview_update = {
                let getter = getter.clone();
                let preview = preview_label.clone();
                Rc::new(move || {
                    preview.set_text(&format!("Replacement: {}", getter()));
                })
            };
            preview_update();
            let p = preview_update.clone();
            combo.connect_selected_notify(move |_| p());
            if let Some((check, entry)) = &raw_check {
                let p = preview_update.clone();
                check.connect_toggled(move |_| p());
                let p = preview_update.clone();
                entry.connect_changed(move |_| p());
            }
        }
        util::EditorKind::Suggestions => {
            let entry = gtk::Entry::new();
            entry.set_text(&current);
            content.append(&labeled("Raw value / search (edit freely)", &entry));

            let hint = gtk::Label::new(Some(&format!(
                "Suggestions ({}) - click a suggestion to use it, or keep raw text",
                plan.choices.len()
            )));
            hint.set_xalign(0.0);
            hint.add_css_class("caption");
            hint.add_css_class("dim-label");
            content.append(&hint);

            let list = gtk::ListBox::new();
            list.set_selection_mode(gtk::SelectionMode::None);
            list.set_activate_on_single_click(true);
            for choice in &plan.choices {
                let text = util::choice_display(choice);
                let label = gtk::Label::new(Some(&text));
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_margin_top(4);
                label.set_margin_bottom(4);
                label.set_margin_start(6);
                label.set_margin_end(6);
                if choice.deprecated {
                    label.add_css_class("nve-warning");
                }
                let row = gtk::ListBoxRow::new();
                row.set_child(Some(&label));
                row.set_activatable(true);
                list.append(&row);
            }
            let scrolled = gtk::ScrolledWindow::new();
            scrolled.set_min_content_height(150);
            scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
            scrolled.set_child(Some(&list));
            content.append(&scrolled);

            let choices_for_list = plan.choices.clone();
            let entry_for_list = entry.clone();
            list.connect_row_activated(move |_, row| {
                if let Some(choice) = choices_for_list.get(row.index() as usize) {
                    entry_for_list.set_text(&choice.value);
                }
            });

            getter = {
                let entry = entry.clone();
                Rc::new(move || entry.text().to_string())
            };
            let preview_update = {
                let getter = getter.clone();
                let preview = preview_label.clone();
                Rc::new(move || {
                    preview.set_text(&format!("Replacement: {}", getter()));
                })
            };
            preview_update();
            let p = preview_update.clone();
            entry.connect_changed(move |_| p());
        }
        util::EditorKind::Raw => {
            let hint = gtk::Label::new(Some("Raw Nix expression (exact replacement)"));
            hint.set_xalign(0.0);
            hint.add_css_class("caption");
            hint.add_css_class("dim-label");
            content.append(&hint);
            let (view, scrolled) = text_view_in_scroll(&current, 170);
            content.append(&scrolled);
            getter = {
                let view = view.clone();
                Rc::new(move || {
                    let buffer = view.buffer();
                    buffer
                        .text(&buffer.start_iter(), &buffer.end_iter(), false)
                        .to_string()
                })
            };
            let preview_update = {
                let getter = getter.clone();
                let preview = preview_label.clone();
                Rc::new(move || {
                    preview.set_text(&format!("Replacement: {}", getter()));
                })
            };
            preview_update();
            let p = preview_update.clone();
            view.buffer().connect_changed(move |_| p());
        }
    }

    content.append(&preview_label);
    let error = error_label();
    content.append(&error);

    let (row, apply, cancel) = button_row("Apply", false);
    content.append(&row);
    let dialog_c = dialog.clone();
    cancel.connect_clicked(move |_| dialog_c.close());

    let shared_apply = shared.clone();
    let ui_apply = ui.clone();
    let dialog_apply = dialog.clone();
    apply.connect_clicked(move |_| {
        let replacement = getter();
        if replacement.trim().is_empty() {
            set_error(
                &error,
                "Replacement must not be empty (use \"\" for an empty string).",
            );
            return;
        }
        let Some((file, hash)) = current_file_hash(&shared_apply) else {
            set_error(&error, "No file is loaded.");
            return;
        };
        let result = {
            let mut state = shared_apply.borrow_mut();
            state
                .workspace
                .edit_field(&file, &hash, &node_id, &replacement)
        };
        dialog_apply.close();
        finish_edit(
            &shared_apply,
            &ui_apply,
            &file,
            result,
            &format!("Edited field {label}"),
        );
    });

    dialog.present();
}

pub fn open_add_field_dialog(
    shared: &Shared,
    ui: &UiRef,
    container_id: String,
    prefill_value: Option<String>,
) {
    let container_label = {
        let state = shared.borrow();
        state
            .model
            .as_ref()
            .and_then(|model| model.node(&container_id))
            .map(util::container_title)
            .unwrap_or_else(|| container_id.clone())
    };
    let (dialog, content) = make_dialog(&ui.window, "Add field", 560);
    let title = gtk::Label::new(Some(&format!("Add field to {container_label}")));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.add_css_class("heading");
    content.append(&title);

    let name_entry = gtk::Entry::new();
    name_entry.set_placeholder_text(Some("field_name"));
    content.append(&labeled("Field name", &name_entry));

    let (value_view, value_scrolled) =
        text_view_in_scroll(prefill_value.as_deref().unwrap_or(""), 140);
    content.append(&labeled("Value expression", &value_scrolled));

    let error = error_label();
    content.append(&error);
    let (row, apply, cancel) = button_row("Add field", false);
    content.append(&row);
    let dialog_c = dialog.clone();
    cancel.connect_clicked(move |_| dialog_c.close());

    let shared_apply = shared.clone();
    let ui_apply = ui.clone();
    let dialog_apply = dialog.clone();
    apply.connect_clicked(move |_| {
        let name = name_entry.text().trim().to_string();
        let buffer = value_view.buffer();
        let value = buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string();
        if name.is_empty() {
            set_error(&error, "Field name must not be empty.");
            return;
        }
        if value.trim().is_empty() {
            set_error(&error, "Value expression must not be empty.");
            return;
        }
        let Some((file, hash)) = current_file_hash(&shared_apply) else {
            set_error(&error, "No file is loaded.");
            return;
        };
        let result = {
            let mut state = shared_apply.borrow_mut();
            state
                .workspace
                .add_field(&file, &hash, &container_id, &name, &value)
        };
        dialog_apply.close();
        finish_edit(
            &shared_apply,
            &ui_apply,
            &file,
            result,
            &format!("Added field {name}"),
        );
    });
    dialog.present();
}

pub fn open_rename_dialog(shared: &Shared, ui: &UiRef, node_id: String, current_name: String) {
    let (dialog, content) = make_dialog(&ui.window, "Rename field", 460);
    let entry = gtk::Entry::new();
    entry.set_text(&current_name);
    content.append(&labeled("New field name or attribute path", &entry));
    let error = error_label();
    content.append(&error);
    let (row, apply, cancel) = button_row("Rename", false);
    content.append(&row);
    let dialog_c = dialog.clone();
    cancel.connect_clicked(move |_| dialog_c.close());

    let shared_apply = shared.clone();
    let ui_apply = ui.clone();
    let dialog_apply = dialog.clone();
    apply.connect_clicked(move |_| {
        let new_name = entry.text().trim().to_string();
        if new_name.is_empty() {
            set_error(&error, "New name must not be empty.");
            return;
        }
        let Some((file, hash)) = current_file_hash(&shared_apply) else {
            set_error(&error, "No file is loaded.");
            return;
        };
        let result = {
            let mut state = shared_apply.borrow_mut();
            state
                .workspace
                .rename_field(&file, &hash, &node_id, &new_name)
        };
        dialog_apply.close();
        finish_edit(
            &shared_apply,
            &ui_apply,
            &file,
            result,
            &format!("Renamed field to {new_name}"),
        );
    });
    dialog.present();
}

pub fn open_delete_field_dialog(
    shared: &Shared,
    ui: &UiRef,
    node_id: String,
    label: String,
    comment_count: usize,
) {
    let file = shared
        .borrow()
        .current_file
        .clone()
        .unwrap_or_else(|| "the current file".to_string());
    let body = if comment_count > 0 {
        format!(
            "Delete field `{label}` from {file}?\nIt owns {comment_count} comment line(s). Choose whether to delete the comments or keep them as orphan comments."
        )
    } else {
        format!("Delete field `{label}` from {file}?")
    };
    let extra = if comment_count > 0 {
        Some((
            "Delete attached comments (unchecked keeps them as orphan comments)",
            false,
        ))
    } else {
        None
    };
    let shared_c = shared.clone();
    let ui_c = ui.clone();
    confirm_dialog(
        &ui.window,
        "Delete field",
        &body,
        "Delete",
        true,
        extra,
        move |delete_comments| {
            let Some((file, hash)) = current_file_hash(&shared_c) else {
                return;
            };
            let result = {
                let mut state = shared_c.borrow_mut();
                state
                    .workspace
                    .delete_field(&file, &hash, &node_id, delete_comments)
            };
            finish_edit(
                &shared_c,
                &ui_c,
                &file,
                result,
                &format!("Deleted field {label}"),
            );
        },
    );
}

pub fn open_comment_dialog(shared: &Shared, ui: &UiRef, node_id: String, initial: String) {
    let (dialog, content) = make_dialog(&ui.window, "Edit comment", 520);
    let hint = gtk::Label::new(Some(
        "Comment text placed directly above the node. Leave empty to remove the comment.",
    ));
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    hint.add_css_class("dim-label");
    content.append(&hint);
    let (view, scrolled) = text_view_in_scroll(&initial, 150);
    content.append(&scrolled);
    let error = error_label();
    content.append(&error);
    let (row, apply, cancel) = button_row("Apply comment", false);
    content.append(&row);
    let dialog_c = dialog.clone();
    cancel.connect_clicked(move |_| dialog_c.close());

    let shared_apply = shared.clone();
    let ui_apply = ui.clone();
    let dialog_apply = dialog.clone();
    apply.connect_clicked(move |_| {
        let buffer = view.buffer();
        let comment = buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string();
        let Some((file, hash)) = current_file_hash(&shared_apply) else {
            set_error(&error, "No file is loaded.");
            return;
        };
        let result = {
            let mut state = shared_apply.borrow_mut();
            state
                .workspace
                .set_comment(&file, &hash, &node_id, &comment)
        };
        dialog_apply.close();
        let message = if comment.trim().is_empty() {
            "Removed comment".to_string()
        } else {
            "Updated comment".to_string()
        };
        finish_edit(&shared_apply, &ui_apply, &file, result, &message);
    });
    dialog.present();
}

pub fn open_nest_confirm(shared: &Shared, ui: &UiRef, field_id: String, label: String) {
    let body = format!(
        "Convert flat attribute path field `{label}` into a nested attribute set? This is an explicit structural source edit; original formatting is preserved by the edit engine."
    );
    let shared_c = shared.clone();
    let ui_c = ui.clone();
    confirm_dialog(
        &ui.window,
        "Nest field into attrset",
        &body,
        "Nest",
        false,
        None,
        move |_| {
            let Some((file, hash)) = current_file_hash(&shared_c) else {
                return;
            };
            let result = {
                let mut state = shared_c.borrow_mut();
                state
                    .workspace
                    .convert_flat_to_nested(&file, &hash, &field_id)
            };
            finish_edit(
                &shared_c,
                &ui_c,
                &file,
                result,
                "Converted flat path to nested attrset",
            );
        },
    );
}

pub fn open_flatten_confirm(shared: &Shared, ui: &UiRef, container_id: String, label: String) {
    let body = format!(
        "Flatten nested container `{label}` into flat attribute path bindings in its parent? This is an explicit structural source edit."
    );
    let shared_c = shared.clone();
    let ui_c = ui.clone();
    confirm_dialog(
        &ui.window,
        "Flatten container",
        &body,
        "Flatten",
        false,
        None,
        move |_| {
            let Some((file, hash)) = current_file_hash(&shared_c) else {
                return;
            };
            let result = {
                let mut state = shared_c.borrow_mut();
                state
                    .workspace
                    .convert_nested_to_flat(&file, &hash, &container_id)
            };
            finish_edit(
                &shared_c,
                &ui_c,
                &file,
                result,
                "Flattened container to attrpaths",
            );
        },
    );
}

pub fn open_drop_confirm(
    shared: &Shared,
    ui: &UiRef,
    node_id: String,
    dropped_label: String,
    replacement: String,
) {
    let (label, current) = {
        let state = shared.borrow();
        match state
            .model
            .as_ref()
            .and_then(|model| model.node(&node_id).cloned())
        {
            Some(node) => {
                let current = state
                    .model
                    .as_ref()
                    .map(|model| util::field_value_text(model, &node))
                    .unwrap_or_default();
                (util::field_label(&node), current)
            }
            None => return,
        }
    };
    let file = shared
        .borrow()
        .current_file
        .clone()
        .unwrap_or_else(|| "current file".to_string());
    let body = format!(
        "Field: {label} in {file}\nDropped file: {dropped_label}\nCurrent value:\n{}\n\nExact replacement text:\n{replacement}",
        util::truncate_output(current.trim(), 300)
    );
    let shared_c = shared.clone();
    let ui_c = ui.clone();
    confirm_dialog(
        &ui.window,
        "Replace field with dropped file path",
        &body,
        "Apply replacement",
        false,
        None,
        move |_| {
            let Some((file, hash)) = current_file_hash(&shared_c) else {
                return;
            };
            let result = {
                let mut state = shared_c.borrow_mut();
                state
                    .workspace
                    .edit_field(&file, &hash, &node_id, &replacement)
            };
            finish_edit(
                &shared_c,
                &ui_c,
                &file,
                result,
                &format!("Replaced field {label} with {replacement}"),
            );
        },
    );
}

pub fn open_raw_apply_confirm(shared: &Shared, ui: &UiRef, file: String, text: String) {
    let body = format!(
        "Replace the entire contents of {file} with the text from the Raw text tab? The previous contents remain undoable. This writes through the edit engine and autosave debounce."
    );
    let shared_c = shared.clone();
    let ui_c = ui.clone();
    confirm_dialog(
        &ui.window,
        "Apply raw edit",
        &body,
        "Apply raw edit",
        false,
        None,
        move |_| {
            let Some(hash) = shared_c
                .borrow()
                .model
                .as_ref()
                .map(|model| model.hash.clone())
            else {
                return;
            };
            let result = {
                let mut state = shared_c.borrow_mut();
                state.workspace.edit_raw(&file, &hash, &text)
            };
            finish_edit(&shared_c, &ui_c, &file, result, "Applied raw edit");
        },
    );
}
