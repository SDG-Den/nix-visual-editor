use crate::dialogs;
use crate::state::{AppState, NixdMsg, RawNixdMsg, Section, Shared, EDITOR_TABS};
use crate::util;
use crate::views;
use adw::prelude::*;
use gtk::glib;
use gtk::glib::ControlFlow;
use gtk::{Orientation, ScrolledWindow};
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

pub type UiRef = Rc<Ui>;

pub struct Ui {
    pub window: adw::ApplicationWindow,
    pub repo_label: gtk::Label,
    pub file_label: gtk::Label,
    pub hash_label: gtk::Label,
    pub status_label: gtk::Label,
    pub undo_btn: gtk::Button,
    pub redo_btn: gtk::Button,
    pub reload_btn: gtk::Button,
    pub banner: gtk::Box,
    pub banner_label: gtk::Label,
    pub banner_reload_btn: gtk::Button,
    pub reload_repo_btn: gtk::Button,
    pub files_list: gtk::ListBox,
    pub section_stack: gtk::Stack,
    pub notebook: gtk::Notebook,
    pub canvas_area: gtk::DrawingArea,
    pub canvas_zoom_label: gtk::Label,
    pub canvas_filter_toggle: gtk::ToggleButton,
    pub zoom_in_btn: gtk::Button,
    pub zoom_out_btn: gtk::Button,
    pub fit_btn: gtk::Button,
    pub expand_all_btn: gtk::Button,
    pub collapse_all_btn: gtk::Button,
    pub overview_scrolled: ScrolledWindow,
    pub overview_box: gtk::Box,
    pub project_scrolled: ScrolledWindow,
    pub project_box: gtk::Box,
    pub raw_text_view: gtk::TextView,
    pub raw_diag_box: gtk::Box,
    pub raw_span_label: gtk::Label,
    pub raw_info_label: gtk::Label,
    pub raw_apply_btn: gtk::Button,
    pub raw_diag_btn: gtk::Button,
    pub raw_complete_btn: gtk::Button,
    pub raw_hover_btn: gtk::Button,
    pub actions_scrolled: ScrolledWindow,
    pub actions_box: gtk::Box,
    pub inspector_scrolled: ScrolledWindow,
    pub inspector_box: gtk::Box,
}

const CSS: &str = r#"
.nve-card {
  border: 1px solid alpha(currentColor, 0.16);
  border-radius: 8px;
  padding: 8px;
}
.nve-selected {
  outline: 2px solid #3584e4;
  outline-offset: -2px;
  background-color: alpha(#3584e4, 0.10);
}
.nve-leaf {
  background-color: alpha(#3584e4, 0.06);
}
.nve-field {
  border-radius: 6px;
  padding: 4px 6px;
  border: 1px solid alpha(currentColor, 0.10);
}
.nve-active {
  background-color: alpha(#3584e4, 0.22);
  font-weight: bold;
}
.nve-badge {
  padding: 1px 6px;
  border-radius: 6px;
  background-color: alpha(currentColor, 0.10);
  font-size: 0.85em;
}
.nve-leaf-badge {
  background-color: alpha(#2ec27e, 0.25);
}
.nve-comments {
  margin-left: 4px;
}
.nve-comment {
  color: #3f7d3a;
  font-style: italic;
}
.nve-error {
  color: #d1242f;
}
.nve-warning {
  color: #b26a00;
}
.nve-banner {
  background-color: alpha(#e5a50a, 0.25);
  border-bottom: 1px solid alpha(#e5a50a, 0.6);
  padding: 6px 10px;
}
.nve-overview-canvas {
  background-color: alpha(currentColor, 0.02);
}
.nve-canvas-area {
  border-top: 1px solid alpha(currentColor, 0.14);
}
.nve-edge-import { color: #1f73d1; }
.nve-edge-path_reference { color: #d98c1a; }
.nve-edge-module_inclusion { color: #2e9e52; }
.nve-edge-flake_input { color: #8c52c7; }
.nve-edge-lock_resolution { color: #c7406b; }
"#;

pub fn install_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub fn build_ui(app: &gtk::Application, shared: &Shared) -> UiRef {
    install_css();
    let (width, height, initial_tab, initial_section) = {
        let state = shared.borrow();
        (
            state.layout.window_width.unwrap_or(1400).max(820),
            state.layout.window_height.unwrap_or(900).max(560),
            state.active_tab.clone(),
            state.active_section,
        )
    };
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Nix Visual Editor")
        .default_width(width)
        .default_height(height)
        .build();

    // Header bar: file actions, top-level section switcher, repo info, status.
    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(true);
    let undo_btn = gtk::Button::with_label("Undo");
    undo_btn.set_tooltip_text(Some("Undo last text transaction"));
    let redo_btn = gtk::Button::with_label("Redo");
    redo_btn.set_tooltip_text(Some("Redo last undone text transaction"));
    let reload_btn = gtk::Button::with_label("Reload");
    reload_btn.set_tooltip_text(Some("Reload the current file from disk"));
    header.pack_start(&undo_btn);
    header.pack_start(&redo_btn);
    header.pack_start(&reload_btn);

    let section_stack = gtk::Stack::new();
    section_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    section_stack.set_hexpand(true);
    section_stack.set_vexpand(true);
    let switcher = gtk::StackSwitcher::new();
    switcher.set_stack(Some(&section_stack));
    switcher.set_halign(gtk::Align::Center);

    let title_box = gtk::Box::new(Orientation::Vertical, 2);
    title_box.append(&switcher);
    let title_line = gtk::Box::new(Orientation::Horizontal, 10);
    title_line.set_halign(gtk::Align::Center);
    let repo_label = gtk::Label::new(Some("Repo: -"));
    repo_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    repo_label.set_max_width_chars(34);
    repo_label.add_css_class("caption");
    repo_label.add_css_class("dim-label");
    let file_label = gtk::Label::new(Some("File: -"));
    file_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    file_label.set_max_width_chars(26);
    file_label.add_css_class("caption");
    let hash_label = gtk::Label::new(Some("Hash: -"));
    hash_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    hash_label.set_max_width_chars(22);
    hash_label.add_css_class("caption");
    hash_label.add_css_class("monospace");
    title_line.append(&repo_label);
    title_line.append(&file_label);
    title_line.append(&hash_label);
    title_box.append(&title_line);
    header.set_title_widget(Some(&title_box));

    let status_label = gtk::Label::new(Some("Ready"));
    status_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status_label.set_max_width_chars(36);
    status_label.add_css_class("caption");
    status_label.add_css_class("dim-label");
    header.pack_end(&status_label);

    // Banner for conflicts / external changes.
    let banner = gtk::Box::new(Orientation::Horizontal, 8);
    banner.add_css_class("nve-banner");
    banner.set_visible(false);
    let banner_label = gtk::Label::new(None);
    banner_label.set_xalign(0.0);
    banner_label.set_wrap(true);
    banner_label.set_hexpand(true);
    banner_label.set_selectable(true);
    let banner_reload_btn = gtk::Button::with_label("Reload file");
    banner.append(&banner_label);
    banner.append(&banner_reload_btn);

    // Files sidebar: Nix source files only.
    let sidebar = gtk::Box::new(Orientation::Vertical, 6);
    sidebar.set_size_request(232, -1);
    let sidebar_header = gtk::Box::new(Orientation::Horizontal, 6);
    sidebar_header.set_margin_top(8);
    sidebar_header.set_margin_start(8);
    sidebar_header.set_margin_end(8);
    let files_heading = gtk::Label::new(Some("Files"));
    files_heading.set_xalign(0.0);
    files_heading.set_hexpand(true);
    files_heading.add_css_class("heading");
    let reload_repo_btn = gtk::Button::with_label("Reload repo");
    reload_repo_btn.set_tooltip_text(Some("Rescan files, overview, lock graph, and actions"));
    sidebar_header.append(&files_heading);
    sidebar_header.append(&reload_repo_btn);
    sidebar.append(&sidebar_header);
    let files_list = gtk::ListBox::new();
    files_list.set_selection_mode(gtk::SelectionMode::Single);
    files_list.set_activate_on_single_click(true);
    let files_scrolled = ScrolledWindow::new();
    files_scrolled.set_vexpand(true);
    files_scrolled.set_hexpand(true);
    files_scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    files_scrolled.set_child(Some(&files_list));
    sidebar.append(&files_scrolled);
    let sidebar_hint = gtk::Label::new(Some("Drag a file onto a Canvas field or container."));
    sidebar_hint.set_halign(gtk::Align::Start);
    sidebar_hint.set_margin_start(8);
    sidebar_hint.set_margin_end(8);
    sidebar_hint.set_margin_bottom(8);
    sidebar_hint.set_wrap(true);
    sidebar_hint.add_css_class("caption");
    sidebar_hint.add_css_class("dim-label");
    sidebar.append(&sidebar_hint);

    // Editor notebook: Canvas + Raw text only.
    let notebook = gtk::Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);
    notebook.set_scrollable(true);

    // Canvas page: toolbar + custom Cairo canvas.
    let canvas_page = gtk::Box::new(Orientation::Vertical, 0);
    canvas_page.set_hexpand(true);
    canvas_page.set_vexpand(true);
    let canvas_toolbar = gtk::Box::new(Orientation::Horizontal, 6);
    canvas_toolbar.set_margin_top(6);
    canvas_toolbar.set_margin_bottom(6);
    canvas_toolbar.set_margin_start(8);
    canvas_toolbar.set_margin_end(8);
    let zoom_out_btn = gtk::Button::with_label("Zoom out");
    zoom_out_btn.set_tooltip_text(Some("Zoom the canvas out"));
    let zoom_in_btn = gtk::Button::with_label("Zoom in");
    zoom_in_btn.set_tooltip_text(Some("Zoom the canvas in"));
    let fit_btn = gtk::Button::with_label("Fit");
    fit_btn.set_tooltip_text(Some("Fit the whole graph in the canvas viewport"));
    let expand_btn = gtk::Button::with_label("Expand all");
    let collapse_btn = gtk::Button::with_label("Collapse all");
    let canvas_filter_toggle = gtk::ToggleButton::with_label("Expressions");
    canvas_filter_toggle.set_active(shared.borrow().canvas_show_expressions);
    canvas_filter_toggle.set_tooltip_text(Some(
        "Show or hide leaf expression nodes; structural expressions stay visible",
    ));
    let canvas_zoom_label = gtk::Label::new(Some("Zoom: 100%"));
    canvas_zoom_label.add_css_class("caption");
    canvas_zoom_label.add_css_class("dim-label");
    canvas_toolbar.append(&zoom_out_btn);
    canvas_toolbar.append(&zoom_in_btn);
    canvas_toolbar.append(&fit_btn);
    canvas_toolbar.append(&expand_btn);
    canvas_toolbar.append(&collapse_btn);
    canvas_toolbar.append(&canvas_filter_toggle);
    canvas_toolbar.append(&canvas_zoom_label);
    canvas_page.append(&canvas_toolbar);

    let canvas_area = gtk::DrawingArea::new();
    canvas_area.set_hexpand(true);
    canvas_area.set_vexpand(true);
    canvas_area.set_content_height(420);
    canvas_area.set_focusable(true);
    canvas_area.add_css_class("nve-canvas-area");
    canvas_page.append(&canvas_area);
    notebook.append_page(&canvas_page, Some(&gtk::Label::new(Some("Canvas"))));

    // Raw text page (persistent text view, fallback view).
    let raw_root = gtk::Box::new(Orientation::Vertical, 6);
    raw_root.set_margin_top(8);
    raw_root.set_margin_bottom(8);
    raw_root.set_margin_start(8);
    raw_root.set_margin_end(8);
    let raw_header = gtk::Box::new(Orientation::Horizontal, 8);
    let raw_apply_btn = gtk::Button::with_label("Apply raw edit");
    raw_apply_btn.set_tooltip_text(Some(
        "Confirm and replace the whole file with the text below",
    ));
    let raw_diag_btn = gtk::Button::with_label("Nixd diagnostics");
    raw_diag_btn.set_tooltip_text(Some(
        "Request nixd diagnostics for this file in a background thread (explicit action only)",
    ));
    let raw_complete_btn = gtk::Button::with_label("Complete at cursor");
    raw_complete_btn.set_tooltip_text(Some(
        "Request nixd completion at the raw cursor in a background thread (explicit action only)",
    ));
    let raw_hover_btn = gtk::Button::with_label("Hover at cursor");
    raw_hover_btn.set_tooltip_text(Some(
        "Request nixd hover at the raw cursor in a background thread (explicit action only)",
    ));
    let raw_info_label = gtk::Label::new(None);
    raw_info_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    raw_info_label.set_hexpand(true);
    raw_info_label.set_xalign(0.0);
    raw_info_label.add_css_class("caption");
    raw_info_label.add_css_class("dim-label");
    raw_header.append(&raw_apply_btn);
    raw_header.append(&raw_diag_btn);
    raw_header.append(&raw_complete_btn);
    raw_header.append(&raw_hover_btn);
    raw_root.append(&raw_header);
    raw_root.append(&raw_info_label);
    let raw_span_label = gtk::Label::new(None);
    raw_span_label.set_xalign(0.0);
    raw_span_label.set_wrap(true);
    raw_span_label.add_css_class("caption");
    raw_span_label.add_css_class("dim-label");
    raw_root.append(&raw_span_label);

    // Raw text editor on the left, diagnostics/nixd panel on the right.
    let raw_diag_box = gtk::Box::new(Orientation::Vertical, 6);
    raw_diag_box.set_margin_top(8);
    raw_diag_box.set_margin_bottom(8);
    raw_diag_box.set_margin_start(8);
    raw_diag_box.set_margin_end(8);
    let raw_side_scrolled = ScrolledWindow::new();
    raw_side_scrolled.set_size_request(340, -1);
    raw_side_scrolled.set_vexpand(true);
    raw_side_scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    raw_side_scrolled.set_child(Some(&raw_diag_box));
    let raw_text_view = gtk::TextView::new();
    raw_text_view.set_monospace(true);
    raw_text_view.set_wrap_mode(gtk::WrapMode::None);
    raw_text_view.set_hexpand(true);
    raw_text_view.set_vexpand(true);
    let raw_scrolled = ScrolledWindow::new();
    raw_scrolled.set_vexpand(true);
    raw_scrolled.set_hexpand(true);
    raw_scrolled.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    raw_scrolled.set_child(Some(&raw_text_view));
    let raw_paned = gtk::Paned::new(Orientation::Horizontal);
    raw_paned.set_start_child(Some(&raw_scrolled));
    raw_paned.set_end_child(Some(&raw_side_scrolled));
    raw_paned.set_position(620);
    raw_paned.set_resize_start_child(true);
    raw_paned.set_resize_end_child(false);
    raw_paned.set_shrink_start_child(false);
    raw_paned.set_shrink_end_child(false);
    raw_paned.set_hexpand(true);
    raw_paned.set_vexpand(true);
    raw_root.append(&raw_paned);
    notebook.append_page(&raw_root, Some(&gtk::Label::new(Some("Raw text"))));

    if initial_tab == EDITOR_TABS[1] {
        notebook.set_current_page(Some(1));
    } else {
        notebook.set_current_page(Some(0));
    }

    // Repository-level sections.
    let (overview_scrolled, overview_box) = scroll_section_page();
    let (project_scrolled, project_box) = scroll_section_page();
    let (actions_scrolled, actions_box) = scroll_section_page();

    section_stack.add_titled(
        &notebook,
        Some(Section::Editor.stack_name()),
        Section::Editor.label(),
    );
    section_stack.add_titled(
        &overview_scrolled,
        Some(Section::Overview.stack_name()),
        Section::Overview.label(),
    );
    section_stack.add_titled(
        &project_scrolled,
        Some(Section::Project.stack_name()),
        Section::Project.label(),
    );
    section_stack.add_titled(
        &actions_scrolled,
        Some(Section::Actions.stack_name()),
        Section::Actions.label(),
    );
    section_stack.set_visible_child_name(initial_section.stack_name());

    // Inspector.
    let inspector_scrolled = ScrolledWindow::new();
    inspector_scrolled.set_hexpand(false);
    inspector_scrolled.set_vexpand(true);
    inspector_scrolled.set_size_request(330, -1);
    inspector_scrolled.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    let inspector_box = gtk::Box::new(Orientation::Vertical, 6);
    inspector_box.set_margin_top(8);
    inspector_box.set_margin_bottom(8);
    inspector_box.set_margin_start(8);
    inspector_box.set_margin_end(8);
    inspector_scrolled.set_child(Some(&inspector_box));

    // Right paned: section stack + inspector.
    let right_paned = gtk::Paned::new(Orientation::Horizontal);
    right_paned.set_start_child(Some(&section_stack));
    right_paned.set_end_child(Some(&inspector_scrolled));
    right_paned.set_position(760);
    right_paned.set_resize_start_child(true);
    right_paned.set_resize_end_child(false);
    right_paned.set_shrink_start_child(false);
    right_paned.set_shrink_end_child(false);
    right_paned.set_hexpand(true);
    right_paned.set_vexpand(true);

    // Main paned: files sidebar + right paned.
    let main_paned = gtk::Paned::new(Orientation::Horizontal);
    main_paned.set_start_child(Some(&sidebar));
    main_paned.set_end_child(Some(&right_paned));
    main_paned.set_position(240);
    main_paned.set_resize_start_child(false);
    main_paned.set_resize_end_child(true);
    main_paned.set_shrink_start_child(false);
    main_paned.set_shrink_end_child(false);
    main_paned.set_hexpand(true);
    main_paned.set_vexpand(true);

    let content = gtk::Box::new(Orientation::Vertical, 0);
    content.append(&banner);
    content.append(&main_paned);
    content.set_hexpand(true);
    content.set_vexpand(true);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&content));
    window.set_content(Some(&toolbar));

    let ui = Rc::new(Ui {
        window,
        repo_label,
        file_label,
        hash_label,
        status_label,
        undo_btn,
        redo_btn,
        reload_btn,
        banner,
        banner_label,
        banner_reload_btn,
        reload_repo_btn,
        files_list,
        section_stack,
        notebook,
        canvas_area,
        canvas_zoom_label,
        canvas_filter_toggle,
        zoom_in_btn,
        zoom_out_btn,
        fit_btn,
        expand_all_btn: expand_btn,
        collapse_all_btn: collapse_btn,
        overview_scrolled,
        overview_box,
        project_scrolled,
        project_box,
        raw_text_view,
        raw_diag_box,
        raw_span_label,
        raw_info_label,
        raw_apply_btn,
        raw_diag_btn,
        raw_complete_btn,
        raw_hover_btn,
        actions_scrolled,
        actions_box,
        inspector_scrolled,
        inspector_box,
    });
    wire_events(&ui, shared);
    ui
}

fn scroll_section_page() -> (ScrolledWindow, gtk::Box) {
    let scrolled = ScrolledWindow::new();
    scrolled.set_hexpand(true);
    scrolled.set_vexpand(true);
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let content_box = gtk::Box::new(Orientation::Vertical, 6);
    content_box.set_margin_top(10);
    content_box.set_margin_bottom(12);
    content_box.set_margin_start(12);
    content_box.set_margin_end(12);
    scrolled.set_child(Some(&content_box));
    (scrolled, content_box)
}

fn wire_events(ui: &UiRef, shared: &Shared) {
    // Sidebar row activation loads a Nix file and switches to Editor.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.files_list.connect_row_activated(move |_, row| {
            let index = row.index();
            let file = {
                let state = shared.borrow();
                if index >= 0 {
                    state.files.get(index as usize).cloned()
                } else {
                    None
                }
            };
            if let Some(file) = file {
                activate_file(&shared, &ui_c, &file);
            }
        });
    }
    // Reload repo.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.reload_repo_btn.connect_clicked(move |_| {
            {
                let mut state = shared.borrow_mut();
                state.reload_repo();
                state.save_layout(ui_c.window.width(), ui_c.window.height());
            }
            refresh_all(&shared, &ui_c);
        });
    }
    // Top-level section switcher state.
    {
        let shared = shared.clone();
        ui.section_stack
            .connect_visible_child_name_notify(move |stack| {
                if let Some(name) = stack.visible_child_name() {
                    if let Some(section) = Section::from_stack_name(name.as_str()) {
                        shared.borrow_mut().active_section = section;
                    }
                }
            });
    }
    // Editor tabs: only Canvas and Raw text.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.notebook.connect_switch_page(move |_, _, page_num| {
            let name = if page_num as usize == 1 {
                EDITOR_TABS[1]
            } else {
                EDITOR_TABS[0]
            };
            {
                let mut state = shared.borrow_mut();
                state.active_tab = name.to_string();
                state.save_layout(ui_c.window.width(), ui_c.window.height());
            }
            if name == "Raw text" {
                views::raw::sync(&shared, &ui_c);
            }
        });
    }
    // Canvas toolbar.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.zoom_out_btn.connect_clicked(move |_| {
            views::canvas::zoom_out(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.zoom_in_btn.connect_clicked(move |_| {
            views::canvas::zoom_in(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.fit_btn.connect_clicked(move |_| {
            views::canvas::fit_view(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.expand_all_btn.connect_clicked(move |_| {
            views::canvas::expand_all_action(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.collapse_all_btn.connect_clicked(move |_| {
            views::canvas::collapse_all_action(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.canvas_filter_toggle.connect_toggled(move |button| {
            views::canvas::set_expression_filter(&shared, &ui_c, button.is_active());
        });
    }
    // Header undo.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.undo_btn.connect_clicked(move |_| {
            let result = {
                let mut state = shared.borrow_mut();
                match state.current_file.clone() {
                    Some(file) if util::is_nix_source(&file) => {
                        Some((file.clone(), state.workspace.undo(&file)))
                    }
                    _ => None,
                }
            };
            match result {
                Some((file, Ok(model))) => {
                    finish_edit(&shared, &ui_c, &file, Ok(model), "Undid last edit");
                }
                Some((_, Err(err))) => {
                    {
                        let mut state = shared.borrow_mut();
                        state.status = format!("Undo: {err}");
                    }
                    refresh_all(&shared, &ui_c);
                }
                None => {}
            }
        });
    }
    // Header redo.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.redo_btn.connect_clicked(move |_| {
            let result = {
                let mut state = shared.borrow_mut();
                match state.current_file.clone() {
                    Some(file) if util::is_nix_source(&file) => {
                        Some((file.clone(), state.workspace.redo(&file)))
                    }
                    _ => None,
                }
            };
            match result {
                Some((file, Ok(model))) => {
                    finish_edit(&shared, &ui_c, &file, Ok(model), "Redid last edit");
                }
                Some((_, Err(err))) => {
                    {
                        let mut state = shared.borrow_mut();
                        state.status = format!("Redo: {err}");
                    }
                    refresh_all(&shared, &ui_c);
                }
                None => {}
            }
        });
    }
    // Header reload current file / banner reload.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.reload_btn.connect_clicked(move |_| {
            reload_current_action(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.banner_reload_btn.connect_clicked(move |_| {
            reload_current_action(&shared, &ui_c);
        });
    }
    // Raw apply.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.raw_apply_btn.connect_clicked(move |_| {
            let buffer = ui_c.raw_text_view.buffer();
            let text = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string();
            let prepared = {
                let state = shared.borrow();
                let Some(model) = state.model.as_ref() else {
                    return;
                };
                let Some(file) = state.current_file.clone() else {
                    return;
                };
                if !util::is_nix_source(&file) {
                    None
                } else if text == model.source {
                    None
                } else {
                    Some(file)
                }
            };
            match prepared {
                Some(file) => {
                    dialogs::open_raw_apply_confirm(&shared, &ui_c, file, text);
                }
                None => {
                    set_status(&shared, &ui_c, "Raw text unchanged");
                }
            }
        });
    }
    // Fit the canvas once the window has its real viewport allocation.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.window.connect_map(move |_| {
            let shared = shared.clone();
            let ui_c = ui_c.clone();
            glib::timeout_add_local_once(Duration::from_millis(80), move || {
                views::canvas::initial_fit_view(&shared, &ui_c);
            });
        });
    }
    // Explicit background nixd actions for the Raw view.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.raw_diag_btn.connect_clicked(move |_| {
            views::raw::start_diagnostics(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.raw_complete_btn.connect_clicked(move |_| {
            views::raw::start_completion(&shared, &ui_c);
        });
    }
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.raw_hover_btn.connect_clicked(move |_| {
            views::raw::start_hover(&shared, &ui_c);
        });
    }
    // Window close: flush writes and save layout.
    {
        let shared = shared.clone();
        let ui_c = ui.clone();
        ui.window.connect_close_request(move |_| {
            let width = ui_c.window.width();
            let height = ui_c.window.height();
            let (flush_result, save_result) = {
                let mut state = shared.borrow_mut();
                let flush_result = state.workspace.flush();
                let snapshot = state.layout_snapshot(width, height);
                let save_result = state.layout_cache.save(&snapshot);
                state.layout = snapshot;
                (flush_result, save_result)
            };
            if let Err(err) = flush_result {
                eprintln!("failed to flush pending writes: {err}");
            }
            if let Err(err) = save_result {
                eprintln!("failed to save layout cache: {err}");
            }
            glib::Propagation::Proceed
        });
    }
    views::canvas::init(shared, ui);
    start_timers(shared, ui);
}

pub fn set_status(shared: &Shared, ui: &UiRef, message: &str) {
    {
        let mut state = shared.borrow_mut();
        state.status = message.to_string();
    }
    ui.status_label.set_text(message);
    ui.status_label.set_tooltip_text(Some(message));
}

pub fn switch_section(shared: &Shared, ui: &UiRef, section: Section) {
    {
        let mut state = shared.borrow_mut();
        state.active_section = section;
    }
    ui.section_stack
        .set_visible_child_name(section.stack_name());
}

pub fn activate_file(shared: &Shared, ui: &UiRef, file: &str) -> bool {
    if !util::is_nix_source(file) {
        set_status(
            shared,
            ui,
            &format!("Refusing to open non-Nix file {file}; only .nix files open in the editor"),
        );
        return false;
    }
    {
        let mut state = shared.borrow_mut();
        state.load_file(file);
        state.reset_project_data();
        state.active_section = Section::Editor;
        state.save_layout(ui.window.width(), ui.window.height());
    }
    ui.section_stack
        .set_visible_child_name(Section::Editor.stack_name());
    refresh_all(shared, ui);
    true
}

pub fn select_node(shared: &Shared, ui: &UiRef, node_id: &str) {
    {
        let mut state = shared.borrow_mut();
        let exists = state
            .model
            .as_ref()
            .map(|model| model.node(node_id).is_some())
            .unwrap_or(false);
        if !exists {
            return;
        }
        state.selected_id = Some(node_id.to_string());
        if let Some(node) = state.selected_node() {
            state.status = format!("Selected {}", util::field_label(node));
        }
        state.save_layout(ui.window.width(), ui.window.height());
    }
    refresh_all(shared, ui);
}

pub fn finish_edit(
    shared: &Shared,
    ui: &UiRef,
    file: &str,
    result: Result<nve_model::DocumentModel, String>,
    success_msg: &str,
) {
    let error = {
        let mut state = shared.borrow_mut();
        state.apply_edit_result(file, result, success_msg)
    };
    refresh_all(shared, ui);
    if let Some(err) = error {
        if !err.to_ascii_lowercase().contains("changed on disk") {
            dialogs::show_message_dialog(&ui.window, "Edit failed", &err);
        }
    }
}

fn reload_current_action(shared: &Shared, ui: &UiRef) {
    let result = {
        let mut state = shared.borrow_mut();
        state.reload_current_file()
    };
    refresh_all(shared, ui);
    if let Err(err) = result {
        dialogs::show_message_dialog(&ui.window, "Reload failed", &err);
    }
}

pub fn update_header(shared: &Shared, ui: &UiRef) {
    let (repo, file, hash, status) = {
        let state = shared.borrow();
        (
            state.repo.clone(),
            state.current_file.clone(),
            state.model.as_ref().map(|model| model.hash.clone()),
            state.status.clone(),
        )
    };
    ui.repo_label.set_text(&format!("Repo: {}", repo.display()));
    ui.repo_label
        .set_tooltip_text(Some(&repo.display().to_string()));
    ui.file_label
        .set_text(&format!("File: {}", file.as_deref().unwrap_or("(none)")));
    ui.file_label.set_tooltip_text(file.as_deref());
    match hash {
        Some(hash) => {
            let short = format!("Hash: {}", util::short_hash(&hash, 16));
            ui.hash_label.set_text(&short);
            ui.hash_label.set_tooltip_text(Some(&hash));
        }
        None => {
            ui.hash_label.set_text("Hash: -");
            ui.hash_label.set_tooltip_text(None);
        }
    }
    ui.status_label.set_text(&status);
    ui.status_label.set_tooltip_text(Some(&status));
}

pub fn update_banner(shared: &Shared, ui: &UiRef) {
    let message = shared.borrow().banner_message();
    match message {
        Some(message) => {
            ui.banner_label.set_text(&message);
            ui.banner.set_visible(true);
        }
        None => {
            ui.banner.set_visible(false);
            ui.banner_label.set_text("");
        }
    }
}

pub fn refresh_all(shared: &Shared, ui: &UiRef) {
    let scroll_positions = [
        (
            ui.overview_scrolled.vadjustment(),
            ui.overview_scrolled.vadjustment().value(),
        ),
        (
            ui.project_scrolled.vadjustment(),
            ui.project_scrolled.vadjustment().value(),
        ),
        (
            ui.actions_scrolled.vadjustment(),
            ui.actions_scrolled.vadjustment().value(),
        ),
        (
            ui.inspector_scrolled.vadjustment(),
            ui.inspector_scrolled.vadjustment().value(),
        ),
    ];
    update_header(shared, ui);
    update_banner(shared, ui);
    views::sidebar::render(shared, ui);
    views::canvas::update_zoom_label(shared, ui);
    ui.canvas_area.queue_draw();
    views::raw::sync(shared, ui);
    views::overview::render(shared, ui);
    views::project::render(shared, ui);
    views::actions::render(shared, ui);
    views::inspector::render(shared, ui);
    for (adjustment, value) in scroll_positions {
        if value > 0.0 {
            glib::idle_add_local_once(move || {
                adjustment.set_value(value);
            });
        }
    }
}

fn start_timers(shared: &Shared, ui: &UiRef) {
    // Autosave tick, 200 ms.
    {
        let shared = shared.clone();
        let ui = ui.clone();
        glib::timeout_add_local(Duration::from_millis(200), move || {
            let result = {
                let mut state = shared.borrow_mut();
                state.workspace.tick()
            };
            match result {
                Ok(written) if !written.is_empty() => {
                    let msg = format!("Autosaved: {}", written.join(", "));
                    {
                        let mut state = shared.borrow_mut();
                        state.status = msg.clone();
                    }
                    ui.status_label.set_text(&msg);
                }
                Ok(_) => {}
                Err(err) => {
                    let msg = format!("Autosave error: {err}");
                    {
                        let mut state = shared.borrow_mut();
                        state.status = msg.clone();
                    }
                    ui.status_label.set_text(&msg);
                }
            }
            ControlFlow::Continue
        });
    }
    // External change / conflict watcher, 700 ms.
    {
        let shared = shared.clone();
        let ui = ui.clone();
        glib::timeout_add_local(Duration::from_millis(700), move || {
            let changed = {
                let mut state = shared.borrow_mut();
                let events = state.workspace.poll_external();
                let conflicts = state.workspace.conflicts();
                let conflicts_changed = conflicts.len() != state.conflicts.len()
                    || conflicts
                        .iter()
                        .zip(state.conflicts.iter())
                        .any(|(left, right)| {
                            left.file != right.file
                                || left.message != right.message
                                || left.expected_hash != right.expected_hash
                                || left.disk_hash != right.disk_hash
                        });
                let mut changed = !events.is_empty() || conflicts_changed;
                for event in events {
                    if !state.external_events.iter().any(|existing| {
                        existing.file == event.file
                            && existing.kind == event.kind
                            && existing.disk_hash == event.disk_hash
                    }) {
                        state.external_events.push(event);
                        changed = true;
                    }
                }
                state.conflicts = conflicts;
                if changed && (!state.external_events.is_empty() || !state.conflicts.is_empty()) {
                    state.status = "External change or conflict detected - reload to reconcile; external changes are not overwritten automatically".to_string();
                }
                changed
            };
            if changed {
                update_banner(&shared, &ui);
                let status = shared.borrow().status.clone();
                ui.status_label.set_text(&status);
            }
            ControlFlow::Continue
        });
    }
    // Background task results, 100 ms.
    let shared_poll = shared.clone();
    let ui_poll = ui.clone();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        poll_async(&shared_poll, &ui_poll);
        ControlFlow::Continue
    });
}

fn poll_async(shared: &Shared, ui: &UiRef) {
    let mut changed = false;
    let mut reload_after_apply = false;
    {
        let mut state = shared.borrow_mut();
        if let Some(rx) = state.action_rx.take() {
            match rx.try_recv() {
                Ok((action_id, outcome)) => {
                    let ok = matches!(&outcome, Ok(result) if result.state == "success");
                    let msg = match &outcome {
                        Ok(result) => {
                            let label = if result.state.trim().is_empty() {
                                "done"
                            } else {
                                result.state.as_str()
                            };
                            format!("Action {action_id}: {label}")
                        }
                        Err(err) => format!("Action {action_id} failed: {err}"),
                    };
                    state.status = msg;
                    state.action_running = None;
                    state.action_results.insert(action_id.clone(), outcome);
                    if ok && action_id == "lock_update_apply" {
                        state.action_results.remove("lock_update_preview");
                        reload_after_apply = true;
                    }
                    changed = true;
                }
                Err(TryRecvError::Empty) => {
                    state.action_rx = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {
                    state.action_running = None;
                    state.status = "Action worker disconnected".to_string();
                    changed = true;
                }
            }
        }
        if let Some(rx) = state.nixd_rx.take() {
            match rx.try_recv() {
                Ok(NixdMsg::Probe(result)) => {
                    state.nixd_busy = false;
                    match result {
                        Ok(status) => {
                            state.status = format!("nixd probe: {:?}", status.status.state);
                            state.nixd_status = Some(status);
                        }
                        Err(err) => {
                            state.status = format!("nixd probe failed: {err}");
                        }
                    }
                    changed = true;
                }
                Ok(NixdMsg::Completion { target, result }) => {
                    state.nixd_busy = false;
                    state.status = match &result {
                        Ok(choices) => {
                            format!("nixd returned {} choice(s) for {target}", choices.len())
                        }
                        Err(err) => format!("nixd unavailable: {err}"),
                    };
                    state.nixd_completion = Some(result);
                    state.nixd_completion_target = Some(target);
                    changed = true;
                }
                Err(TryRecvError::Empty) => {
                    state.nixd_rx = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {
                    state.nixd_busy = false;
                    state.status = "nixd worker disconnected".to_string();
                    changed = true;
                }
            }
        }
        if let Some(rx) = state.raw_nixd_rx.take() {
            match rx.try_recv() {
                Ok(message) => {
                    let current_file = state.current_file.clone();
                    let current_hash = state.model.as_ref().map(|model| model.hash.clone());
                    match message {
                        RawNixdMsg::Diagnostics {
                            file,
                            base_hash,
                            result,
                        } => {
                            state.raw_diag_busy = false;
                            let fresh = current_file.as_deref() == Some(file.as_str())
                                && current_hash.as_deref() == Some(base_hash.as_str());
                            if fresh {
                                state.status = match &result {
                                    Ok(items) => {
                                        format!(
                                            "nixd diagnostics: {} item(s) for {file}",
                                            items.len()
                                        )
                                    }
                                    Err(err) => {
                                        format!("nixd diagnostics {}: {}", err.state, err.message)
                                    }
                                };
                                state.raw_diag_result = Some(result);
                            } else {
                                state.status =
                                    format!("Discarded stale nixd diagnostics for {file}");
                            }
                        }
                        RawNixdMsg::Completion {
                            file,
                            base_hash,
                            byte_offset,
                            result,
                        } => {
                            state.raw_completion_busy = false;
                            let fresh = current_file.as_deref() == Some(file.as_str())
                                && current_hash.as_deref() == Some(base_hash.as_str());
                            if fresh {
                                state.status = match &result {
                                    Ok(choices) => format!(
                                        "nixd completion: {} choice(s) at byte {byte_offset}",
                                        choices.len()
                                    ),
                                    Err(err) => {
                                        format!("nixd completion {}: {}", err.state, err.message)
                                    }
                                };
                                state.raw_completion_result = Some(result);
                            } else {
                                state.raw_completion_context = None;
                                state.status =
                                    format!("Discarded stale nixd completion for {file}");
                            }
                        }
                        RawNixdMsg::Hover {
                            file,
                            base_hash,
                            byte_offset,
                            result,
                        } => {
                            state.raw_hover_busy = false;
                            let fresh = current_file.as_deref() == Some(file.as_str())
                                && current_hash.as_deref() == Some(base_hash.as_str());
                            if fresh {
                                state.status = match &result {
                                    Ok(Some(text)) => format!(
                                        "nixd hover: {} bytes at offset {byte_offset}",
                                        text.len()
                                    ),
                                    Ok(None) => "nixd hover: no hover information".to_string(),
                                    Err(err) => {
                                        format!("nixd hover {}: {}", err.state, err.message)
                                    }
                                };
                                state.raw_hover_result = Some(result);
                            } else {
                                state.status = format!("Discarded stale nixd hover for {file}");
                            }
                        }
                    }
                    changed = true;
                }
                Err(TryRecvError::Empty) => {
                    state.raw_nixd_rx = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {
                    state.raw_diag_busy = false;
                    state.raw_completion_busy = false;
                    state.raw_hover_busy = false;
                    state.status = "Raw nixd worker disconnected".to_string();
                    changed = true;
                }
            }
        }
        if let Some(rx) = state.eval_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    state.eval_busy = false;
                    state.status = match &result {
                        Ok(result) => format!("Evaluation: {}", result.state),
                        Err(err) => format!("Evaluation error: {err}"),
                    };
                    state.eval_result = Some(result);
                    changed = true;
                }
                Err(TryRecvError::Empty) => {
                    state.eval_rx = Some(rx);
                }
                Err(TryRecvError::Disconnected) => {
                    state.eval_busy = false;
                    state.status = "Evaluation worker disconnected".to_string();
                    changed = true;
                }
            }
        }
    }
    if reload_after_apply {
        let mut state = shared.borrow_mut();
        state.load_overview();
        state.load_lock();
        if let Some(file) = state.current_file.clone() {
            if util::is_nix_source(&file) {
                match state.workspace.reload(&file) {
                    Ok(mut model) => {
                        state.schema.enrich(&mut model);
                        let keep = state
                            .selected_id
                            .clone()
                            .filter(|id| model.node(id).is_some());
                        state.selected_id = keep.or_else(|| AppState::default_selected_id(&model));
                        state.model = Some(model);
                        state.raw_last_reveal = None;
                    }
                    Err(err) => {
                        state.status = format!("Reload after apply failed: {err}");
                    }
                }
            }
        }
        changed = true;
    }
    if changed {
        refresh_all(shared, ui);
    }
}
