use super::attach_drag_source;
use crate::app::UiRef;
use crate::state::Shared;
use gtk::prelude::*;

/// Rebuilds the file rows in the sidebar list box.
pub fn render(shared: &Shared, ui: &UiRef) {
    let (files, current) = {
        let state = shared.borrow();
        (state.files.clone(), state.current_file.clone())
    };
    while let Some(child) = ui.files_list.first_child() {
        ui.files_list.remove(&child);
    }
    if files.is_empty() {
        let empty = gtk::Label::new(Some("No .nix files found"));
        empty.add_css_class("dim-label");
        empty.set_margin_top(12);
        ui.files_list.append(&empty);
        return;
    }
    for file in files {
        let row = gtk::ListBoxRow::new();
        row.set_activatable(true);
        row.set_tooltip_text(Some(&format!(
            "{file} - drag into a field to create a relative path"
        )));
        let label = gtk::Label::new(Some(&file));
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        label.set_margin_top(7);
        label.set_margin_bottom(7);
        label.set_margin_start(8);
        label.set_margin_end(8);
        row.set_child(Some(&label));
        if current.as_deref() == Some(file.as_str()) {
            row.add_css_class("nve-active");
        }
        attach_drag_source(&row, &file);
        ui.files_list.append(&row);
    }
}
