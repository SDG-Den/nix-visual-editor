pub mod actions;
pub mod canvas;
pub mod inspector;
pub mod overview;
pub mod project;
pub mod raw;
pub mod sidebar;

use crate::app::{select_node, UiRef};
use crate::state::Shared;
use crate::util;
use gtk::glib::prelude::*;
use gtk::prelude::*;

pub fn clear_container(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

pub fn text_label(text: &str, classes: &[&str]) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_selectable(false);
    for class in classes {
        label.add_css_class(class);
    }
    label
}

pub fn selectable_mono(text: &str, classes: &[&str]) -> gtk::Label {
    let label = text_label(text, classes);
    label.add_css_class("monospace");
    label.set_selectable(true);
    label
}

pub fn badge(text: &str, extra_class: Option<&str>) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("nve-badge");
    if let Some(class) = extra_class {
        label.add_css_class(class);
    }
    label.set_valign(gtk::Align::Center);
    label
}

pub fn section_heading(text: &str) -> gtk::Label {
    text_label(text, &["heading"])
}

pub fn caption(text: &str) -> gtk::Label {
    text_label(text, &["caption", "dim-label"])
}

pub fn card() -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
    card.add_css_class("nve-card");
    card.set_margin_top(4);
    card.set_margin_bottom(4);
    card.set_margin_start(4);
    card.set_margin_end(4);
    card
}

pub fn append_comments(parent: &gtk::Box, comments: &[String]) {
    if comments.is_empty() {
        return;
    }
    let block = gtk::Box::new(gtk::Orientation::Vertical, 0);
    block.add_css_class("nve-comments");
    for comment in comments {
        let label = text_label(&util::comment_display(comment), &["nve-comment"]);
        label.set_wrap(false);
        block.append(&label);
    }
    parent.append(&block);
}

pub fn append_diagnostics(parent: &gtk::Box, diagnostics: &[String]) {
    for diagnostic in diagnostics {
        let label = text_label(diagnostic, &["nve-error"]);
        label.set_selectable(true);
        parent.append(&label);
    }
}

pub fn attach_select(widget: &impl IsA<gtk::Widget>, node_id: String, shared: &Shared, ui: &UiRef) {
    let gesture = gtk::GestureClick::new();
    gesture.set_button(gtk::gdk::BUTTON_PRIMARY);
    let shared = shared.clone();
    let ui = ui.clone();
    gesture.connect_pressed(move |_, _, _, _| {
        select_node(&shared, &ui, &node_id);
    });
    widget.add_controller(gesture);
}

pub fn attach_drag_source(widget: &impl IsA<gtk::Widget>, path: &str) {
    let source = gtk::DragSource::new();
    source.set_actions(gtk::gdk::DragAction::COPY);
    let path = path.to_string();
    source.connect_prepare(move |_, _, _| {
        let value = path.to_value();
        Some(gtk::gdk::ContentProvider::for_value(&value))
    });
    widget.add_controller(source);
}

/// Runs an edit through the workspace using the current file and base hash.
pub fn run_workspace_edit<F>(shared: &Shared, ui: &UiRef, success_msg: &str, f: F)
where
    F: FnOnce(&mut nve_edit::Workspace, &str, &str) -> Result<nve_model::DocumentModel, String>,
{
    let context = {
        let state = shared.borrow();
        match (
            state.current_file.clone(),
            state.model.as_ref().map(|model| model.hash.clone()),
        ) {
            (Some(file), Some(hash)) => Some((file, hash)),
            _ => None,
        }
    };
    let Some((file, hash)) = context else {
        crate::dialogs::show_message_dialog(
            &ui.window,
            "No file loaded",
            "Load a file before editing.",
        );
        return;
    };
    let result = {
        let mut state = shared.borrow_mut();
        f(&mut state.workspace, &file, &hash)
    };
    crate::app::finish_edit(shared, ui, &file, result, success_msg);
}

pub fn detail_grid(parent: &gtk::Box, rows: &[(&str, String)]) {
    let grid = gtk::Grid::new();
    grid.set_column_spacing(10);
    grid.set_row_spacing(3);
    grid.set_hexpand(true);
    for (index, (key, value)) in rows.iter().enumerate() {
        let key_label = text_label(key, &["caption", "dim-label"]);
        key_label.set_valign(gtk::Align::Start);
        key_label.set_size_request(92, -1);
        let value_label = text_label(value, &["monospace"]);
        value_label.set_hexpand(true);
        value_label.set_max_width_chars(28);
        value_label.set_selectable(true);
        grid.attach(&key_label, 0, index as i32, 1, 1);
        grid.attach(&value_label, 1, index as i32, 1, 1);
    }
    parent.append(&grid);
}
