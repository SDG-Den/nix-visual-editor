use super::{
    append_diagnostics, badge, caption, card, clear_container, section_heading, text_label,
};
use crate::app::{activate_file, refresh_all, set_status, switch_section, UiRef};
use crate::state::{Section, Shared};
use crate::util;
use gtk::prelude::*;
use gtk::Orientation;
use nve_model::{FileOverview, OverviewEdge, OverviewNode};
use std::f64::consts::PI;
use std::path::PathBuf;

pub fn render(shared: &Shared, ui: &UiRef) {
    clear_container(&ui.overview_box);
    let (overview, error, filters, focus, current_file, repo, files) = {
        let state = shared.borrow();
        (
            state.overview.clone(),
            state.overview_error.clone(),
            state.overview_filters.clone(),
            state.overview_focus,
            state.current_file.clone(),
            state.repo.clone(),
            state.files.clone(),
        )
    };

    let header = gtk::Box::new(Orientation::Horizontal, 8);
    header.append(&section_heading("Repository file overview"));
    let refresh = gtk::Button::with_label("Refresh overview");
    {
        let shared = shared.clone();
        let ui = ui.clone();
        refresh.connect_clicked(move |_| {
            {
                let mut state = shared.borrow_mut();
                state.load_overview();
                let error = state.overview_error.clone();
                state.status = match error {
                    Some(err) => format!("Overview error: {err}"),
                    None => "Overview refreshed".to_string(),
                };
            }
            refresh_all(&shared, &ui);
        });
    }
    header.append(&refresh);
    ui.overview_box.append(&header);

    let filter_bar = gtk::Box::new(Orientation::Horizontal, 6);
    filter_bar.set_margin_top(4);
    filter_bar.set_margin_bottom(2);
    filter_bar.set_valign(gtk::Align::Start);
    for kind in util::OVERVIEW_EDGE_KINDS {
        let active = filters.get(kind).copied().unwrap_or(true);
        let button = gtk::ToggleButton::new();
        button.set_valign(gtk::Align::Center);
        button.set_active(active);
        button.set_tooltip_text(Some(&format!("Show or hide {kind} edges")));
        let child = gtk::Box::new(Orientation::Horizontal, 4);
        let dot = gtk::Label::new(Some("●"));
        dot.add_css_class(&format!("nve-edge-{kind}"));
        child.append(&dot);
        child.append(&gtk::Label::new(Some(&kind.replace('_', " "))));
        button.set_child(Some(&child));
        {
            let shared = shared.clone();
            let ui = ui.clone();
            let kind = kind.to_string();
            button.connect_toggled(move |button| {
                {
                    let mut state = shared.borrow_mut();
                    state
                        .overview_filters
                        .insert(kind.clone(), button.is_active());
                }
                refresh_all(&shared, &ui);
            });
        }
        filter_bar.append(&button);
    }
    ui.overview_box.append(&filter_bar);

    let focus_row = gtk::Box::new(Orientation::Horizontal, 8);
    focus_row.set_valign(gtk::Align::Start);
    focus_row.set_margin_bottom(4);
    let focus_button = gtk::ToggleButton::with_label("Focus / Show all");
    focus_button.set_valign(gtk::Align::Center);
    focus_button.set_active(focus);
    focus_button.set_tooltip_text(Some(
        "Show only the current file, root flake, and direct neighbors",
    ));
    {
        let shared = shared.clone();
        let ui = ui.clone();
        focus_button.connect_toggled(move |button| {
            {
                let mut state = shared.borrow_mut();
                state.overview_focus = button.is_active();
            }
            refresh_all(&shared, &ui);
        });
    }
    focus_row.append(&focus_button);
    let focus_label = if focus {
        "Focus: ON (current file and direct neighbors)"
    } else {
        "Focus: OFF (showing all nodes and edges)"
    };
    focus_row.append(&caption(focus_label));
    ui.overview_box.append(&focus_row);

    if let Some(error) = error {
        let error_card = card();
        error_card.append(&text_label(
            &format!("Overview unavailable: {error}"),
            &["nve-error"],
        ));
        error_card.append(&caption(
            "The node and edge list is unavailable until the overview tool succeeds.",
        ));
        ui.overview_box.append(&error_card);
        return;
    }
    let Some(overview) = overview else {
        ui.overview_box
            .append(&caption("No overview has been loaded yet."));
        return;
    };

    ui.overview_box.append(&caption(&format!(
        "Overlay state: {:?} | source: {:?} | root: {}",
        overview.meta.state, overview.meta.source, overview.root
    )));
    if !overview.diagnostics.is_empty() {
        let diag_card = card();
        diag_card.append(&section_heading("Overview diagnostics"));
        append_diagnostics(&diag_card, &overview.diagnostics);
        ui.overview_box.append(&diag_card);
    }

    let (nodes, edges) =
        util::filter_overview(&overview, &filters, focus, current_file.as_deref(), &repo);
    ui.overview_box.append(&caption(&format!(
        "{} node(s), {} edge(s) shown",
        nodes.len(),
        edges.len()
    )));

    render_diagram(
        shared,
        ui,
        &overview,
        &nodes,
        &edges,
        &current_file,
        &repo,
        &files,
    );
    render_nodes_list(shared, ui, &nodes, &repo, &files);
    render_edges_list(shared, ui, &nodes, &edges, &repo, &files);
}

#[allow(clippy::too_many_arguments)]
fn render_diagram(
    shared: &Shared,
    ui: &UiRef,
    overview: &FileOverview,
    nodes: &[OverviewNode],
    edges: &[OverviewEdge],
    current_file: &Option<String>,
    repo: &PathBuf,
    _files: &[String],
) {
    if nodes.is_empty() {
        ui.overview_box
            .append(&caption("No nodes match the current filters."));
        return;
    }
    let layout = util::overview_layout(nodes, Some(overview.root.as_str()));
    let max_x =
        layout.iter().map(|b| b.x + b.width).fold(0.0_f64, f64::max) + util::OVERVIEW_MARGIN_X;
    let max_y = layout
        .iter()
        .map(|b| b.y + b.height)
        .fold(0.0_f64, f64::max)
        + util::OVERVIEW_MARGIN_Y;
    let area = gtk::DrawingArea::new();
    area.set_content_width(max_x.max(600.0) as i32);
    area.set_content_height(max_y.max(180.0) as i32);
    area.set_hexpand(true);
    area.set_halign(gtk::Align::Start);
    area.add_css_class("nve-overview-canvas");

    let draw_nodes = nodes.to_vec();
    let draw_edges = edges.to_vec();
    let draw_layout = layout.clone();
    let draw_focus_nodes: std::collections::HashSet<String> = nodes
        .iter()
        .filter(|node| {
            current_file.is_some()
                && util::overview_node_rel_path(node, repo).as_deref() == current_file.as_deref()
        })
        .map(|node| node.id.clone())
        .collect();
    let draw_current = current_file.clone();
    area.set_draw_func(move |_, cr, _width, _height| {
        cr.set_source_rgba(0.5, 0.5, 0.5, 0.06);
        let _ = cr.paint();

        let box_for = |id: &str| draw_layout.iter().find(|b| b.id == id);
        for edge in &draw_edges {
            let (Some(source), Some(target)) = (box_for(&edge.source), box_for(&edge.target))
            else {
                continue;
            };
            let (r, g, b) = edge_color(&edge.kind);
            cr.set_source_rgba(r, g, b, 0.85);
            cr.set_line_width(1.8);
            if edge.unresolved {
                cr.set_dash(&[5.0, 4.0], 0.0);
            } else {
                cr.set_dash(&[], 0.0);
            }
            let x1 = source.x + source.width;
            let y1 = source.y + source.height / 2.0;
            let x2 = target.x;
            let y2 = target.y + target.height / 2.0;
            cr.move_to(x1, y1);
            if x2 >= x1 {
                let bend = ((x2 - x1) / 2.0).max(24.0);
                cr.curve_to(x1 + bend, y1, x2 - bend, y2, x2, y2);
            } else {
                let bend = 48.0;
                cr.curve_to(x1 + bend, y1 + 20.0, x2 - bend, y2 + 20.0, x2, y2);
            }
            let _ = cr.stroke();
        }
        cr.set_dash(&[], 0.0);

        cr.select_font_face(
            "Sans",
            gtk::cairo::FontSlant::Normal,
            gtk::cairo::FontWeight::Normal,
        );
        cr.set_font_size(12.0);
        for b in &draw_layout {
            let highlighted = draw_focus_nodes.contains(&b.id);
            let node = draw_nodes.iter().find(|node| node.id == b.id);
            let (fill_r, fill_g, fill_b) = if highlighted {
                (0.80, 0.90, 1.0)
            } else if let Some(node) = node {
                match util::overview_node_column(&node.kind, false) {
                    0 => (0.98, 0.93, 0.82),
                    2 => (0.92, 0.88, 0.98),
                    _ => (0.92, 0.95, 0.98),
                }
            } else {
                (0.94, 0.94, 0.94)
            };
            rounded_rect(cr, b.x, b.y, b.width, b.height, 8.0);
            cr.set_source_rgba(fill_r, fill_g, fill_b, 1.0);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(0.35, 0.35, 0.4, 0.8);
            cr.set_line_width(if highlighted { 2.2 } else { 1.2 });
            let _ = cr.stroke();

            let label = truncate_label(&b.label, 27);
            cr.set_source_rgba(0.1, 0.1, 0.12, 1.0);
            cr.move_to(b.x + 8.0, b.y + 19.0);
            let _ = cr.show_text(&label);
            if let Some(node) = node {
                cr.set_font_size(9.0);
                cr.set_source_rgba(0.35, 0.35, 0.4, 1.0);
                cr.move_to(b.x + 8.0, b.y + 34.0);
                let kind = truncate_label(&node.kind, 32);
                let _ = cr.show_text(&kind);
                cr.set_font_size(12.0);
            }
        }
        let _ = draw_current;
    });

    let gesture = gtk::GestureClick::new();
    gesture.set_button(gtk::gdk::BUTTON_PRIMARY);
    let shared_click = shared.clone();
    let ui_click = ui.clone();
    let click_nodes = nodes.to_vec();
    let click_layout = layout.clone();
    let click_repo = repo.clone();
    let click_files = _files.to_vec();
    gesture.connect_pressed(move |_, _, x, y| {
        if let Some(id) = util::hit_test_layout(&click_layout, x, y) {
            if let Some(node) = click_nodes.iter().find(|node| node.id == id) {
                if let Some(action) = util::overview_node_action(node, &click_repo, &click_files) {
                    run_overview_action(&shared_click, &ui_click, action);
                } else {
                    set_status(
                        &shared_click,
                        &ui_click,
                        &format!("Overview node {} has no openable target", node.label),
                    );
                }
            }
        }
    });
    area.add_controller(gesture);

    let frame = gtk::Frame::new(None);
    frame.set_child(Some(&area));
    frame.set_margin_top(4);
    frame.set_margin_bottom(4);
    ui.overview_box.append(&frame);
    ui.overview_box.append(&caption(
        "Canvas legend: root flake (yellow), files (blue), lock/external inputs (purple). Click a file box to open it.",
    ));
}

fn render_nodes_list(
    shared: &Shared,
    ui: &UiRef,
    nodes: &[OverviewNode],
    repo: &PathBuf,
    files: &[String],
) {
    let heading = gtk::Box::new(Orientation::Horizontal, 8);
    heading.append(&section_heading(&format!("Nodes ({})", nodes.len())));
    ui.overview_box.append(&heading);
    if nodes.is_empty() {
        ui.overview_box.append(&caption("No overview nodes."));
        return;
    }
    for node in nodes {
        let row = card();
        row.add_css_class("nve-overview-node");
        let top = gtk::Box::new(Orientation::Horizontal, 6);
        let labels_box = gtk::Box::new(Orientation::Horizontal, 6);
        labels_box.append(&text_label(&node.label, &["heading"]));
        labels_box.append(&badge(&node.kind, None));
        if let Some(path) = util::overview_node_rel_path(node, repo) {
            labels_box.append(&caption(&path));
        }
        let action = util::overview_node_action(node, repo, files);
        if let Some(action) = action {
            let title_button = gtk::Button::new();
            title_button.add_css_class("flat");
            title_button.set_hexpand(true);
            title_button.set_child(Some(&labels_box));
            title_button.set_tooltip_text(Some("Click to open this overview node"));
            {
                let shared = shared.clone();
                let ui = ui.clone();
                let action = action.clone();
                title_button.connect_clicked(move |_| {
                    run_overview_action(&shared, &ui, action.clone());
                });
            }
            top.append(&title_button);
            let open = gtk::Button::with_label(&overview_action_label(&action));
            {
                let shared = shared.clone();
                let ui = ui.clone();
                let action = action.clone();
                open.connect_clicked(move |_| {
                    run_overview_action(&shared, &ui, action.clone());
                });
            }
            top.append(&open);
        } else {
            top.append(&labels_box);
            top.append(&caption("not openable"));
        }
        row.append(&top);
        if !node.tags.is_empty() {
            row.append(&caption(&format!("tags: {}", node.tags.join(", "))));
        }
        if let Some(detail) = node.meta.detail.as_ref().filter(|d| !d.is_empty()) {
            row.append(&caption(&format!(
                "state: {:?} - {detail}",
                node.meta.state
            )));
        }
        ui.overview_box.append(&row);
    }
}

fn render_edges_list(
    shared: &Shared,
    ui: &UiRef,
    nodes: &[OverviewNode],
    edges: &[OverviewEdge],
    repo: &PathBuf,
    files: &[String],
) {
    let heading = gtk::Box::new(Orientation::Horizontal, 8);
    heading.append(&section_heading(&format!("Edges ({})", edges.len())));
    ui.overview_box.append(&heading);
    if edges.is_empty() {
        ui.overview_box
            .append(&caption("No edges for the current filters."));
        return;
    }
    let label_for = |id: &str| -> String {
        nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.label.clone())
            .unwrap_or_else(|| id.to_string())
    };
    for edge in edges {
        let row = card();
        row.add_css_class("nve-overview-edge");
        let top = gtk::Box::new(Orientation::Horizontal, 6);
        let dot = gtk::Label::new(Some("●"));
        dot.add_css_class(&format!("nve-edge-{}", edge.kind));
        top.append(&dot);
        let text = format!(
            "{} -{}→ {}{}",
            label_for(&edge.source),
            edge.kind,
            label_for(&edge.target),
            if edge.unresolved { " (unresolved)" } else { "" }
        );
        let text_label_widget = text_label(&text, &[]);
        text_label_widget.set_selectable(true);
        text_label_widget.set_hexpand(true);
        top.append(&text_label_widget);
        if edge.unresolved {
            top.append(&badge("unresolved", Some("nve-warning")));
        }
        row.append(&top);
        if let Some(label) = edge.label.as_ref().filter(|label| !label.is_empty()) {
            row.append(&caption(label));
        }
        let buttons = gtk::Box::new(Orientation::Horizontal, 4);
        for endpoint in [&edge.source, &edge.target] {
            if let Some(node) = nodes.iter().find(|node| &node.id == endpoint) {
                if let Some(action) = util::overview_node_action(node, repo, files) {
                    let button = gtk::Button::with_label(&overview_action_label(&action));
                    let shared = shared.clone();
                    let ui = ui.clone();
                    button.connect_clicked(move |_| {
                        run_overview_action(&shared, &ui, action.clone());
                    });
                    buttons.append(&button);
                }
            }
        }
        row.append(&buttons);
        ui.overview_box.append(&row);
    }
}

fn overview_action_label(action: &util::OverviewAction) -> String {
    match action {
        util::OverviewAction::OpenFile(file) => format!("Open {file}"),
        util::OverviewAction::OpenProject => "Show lock graph".to_string(),
    }
}

fn run_overview_action(shared: &Shared, ui: &UiRef, action: util::OverviewAction) {
    match action {
        util::OverviewAction::OpenFile(file) => {
            activate_file(shared, ui, &file);
        }
        util::OverviewAction::OpenProject => {
            switch_section(shared, ui, Section::Project);
        }
    }
}

fn edge_color(kind: &str) -> (f64, f64, f64) {
    match kind {
        "import" => (0.12, 0.45, 0.82),
        "path_reference" => (0.85, 0.55, 0.10),
        "module_inclusion" => (0.18, 0.62, 0.32),
        "flake_input" => (0.55, 0.32, 0.78),
        "lock_resolution" => (0.78, 0.25, 0.42),
        _ => (0.45, 0.45, 0.5),
    }
}

fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cr.close_path();
}

fn truncate_label(label: &str, max_chars: usize) -> String {
    let count = label.chars().count();
    if count <= max_chars {
        label.to_string()
    } else {
        let mut text: String = label.chars().take(max_chars.saturating_sub(1)).collect();
        text.push('…');
        text
    }
}
