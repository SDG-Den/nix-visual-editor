use crate::app::{refresh_all, UiRef};
use crate::canvas_model::{
    build_canvas_graph, clamp_zoom, fit_transform, initial_transform, CanvasDropTarget,
    CanvasField, CanvasGraph, CanvasHit, CanvasHitKind, CanvasNode, CanvasNodeKind,
    CanvasTransform, EdgeKind, CONTAINER_HEADER_HEIGHT, FIELD_CHIPS_HEIGHT, LINE_HEIGHT,
};
use crate::dialogs;
use crate::state::Shared;
use crate::util;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

const BG: (f64, f64, f64) = (0.953, 0.965, 0.980);
const INK: (f64, f64, f64) = (0.122, 0.145, 0.176);
const MUTED: (f64, f64, f64) = (0.369, 0.416, 0.475);
const BORDER: (f64, f64, f64) = (0.760, 0.800, 0.847);
const ACCENT: (f64, f64, f64) = (0.106, 0.459, 0.824);
const COMMENT: (f64, f64, f64) = (0.200, 0.490, 0.220);
const ERROR: (f64, f64, f64) = (0.820, 0.141, 0.176);
const WARN: (f64, f64, f64) = (0.706, 0.420, 0.030);

pub fn current_graph_from_state(state: &crate::state::AppState) -> Option<CanvasGraph> {
    let model = state.model.as_ref()?;
    Some(build_canvas_graph(
        model,
        &state.collapsed,
        state.canvas_show_expressions,
    ))
}

pub fn current_transform(state: &crate::state::AppState) -> CanvasTransform {
    CanvasTransform::new(state.canvas_zoom, state.canvas_pan.0, state.canvas_pan.1)
}

pub fn init(shared: &Shared, ui: &UiRef) {
    install_draw(shared, ui);
    install_click(shared, ui);
    install_pan(shared, ui);
    install_scroll(shared, ui);
    install_drop(shared, ui);
}

fn install_draw(shared: &Shared, ui: &UiRef) {
    let shared = shared.clone();
    let zoom_label = ui.canvas_zoom_label.clone();
    ui.canvas_area
        .set_draw_func(move |_area, cr, width, height| {
            let width = width as f64;
            let height = height as f64;
            let prepared = {
                let mut state = shared.borrow_mut();
                match state.model.as_ref() {
                    Some(model) => {
                        let graph = build_canvas_graph(
                            model,
                            &state.collapsed,
                            state.canvas_show_expressions,
                        );
                        if state.canvas_needs_fit && width > 20.0 && height > 20.0 {
                            let fit = initial_transform(graph.bounds, width, height, 28.0);
                            state.canvas_zoom = fit.zoom;
                            state.canvas_pan = (fit.pan_x, fit.pan_y);
                            state.canvas_needs_fit = false;
                        }
                        let transform = CanvasTransform {
                            zoom: clamp_zoom(state.canvas_zoom),
                            pan_x: state.canvas_pan.0,
                            pan_y: state.canvas_pan.1,
                        };
                        Some((graph, transform, state.selected_id.clone()))
                    }
                    None => None,
                }
            };
            let Some((graph, transform, selected)) = prepared else {
                zoom_label.set_text("Zoom: 100%");
                draw_empty(
                    cr,
                    width,
                    height,
                    "No Nix file open. Select a .nix file in the Files sidebar.",
                );
                return;
            };
            zoom_label.set_text(&format!(
                "Zoom: {}%",
                (transform.zoom * 100.0).round() as i32
            ));
            draw_canvas(cr, width, height, &graph, &transform, selected.as_deref());
        });
}

fn install_click(shared: &Shared, ui: &UiRef) {
    let area = ui.canvas_area.clone();
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let shared = shared.clone();
    let ui = ui.clone();
    click.connect_pressed(move |_area, presses, x, y| {
        let hit = {
            let state = shared.borrow();
            match current_graph_from_state(&state) {
                Some(graph) => {
                    let transform = current_transform(&state);
                    let world = transform.screen_to_world(x, y);
                    graph.hit_test(world.0, world.1)
                }
                None => None,
            }
        };
        let Some(hit) = hit else {
            return;
        };
        if presses >= 2 {
            handle_double_click(&shared, &ui, &hit);
        } else {
            crate::app::select_node(&shared, &ui, &hit.id);
        }
    });
    area.add_controller(click);
}

fn install_pan(shared: &Shared, ui: &UiRef) {
    let drag = gtk::GestureDrag::new();
    drag.set_button(gtk::gdk::BUTTON_PRIMARY);
    let pan_start: Rc<RefCell<Option<(f64, f64)>>> = Rc::new(RefCell::new(None));
    {
        let shared = shared.clone();
        let pan_start = pan_start.clone();
        drag.connect_drag_begin(move |_area, start_x, start_y| {
            let start = {
                let state = shared.borrow();
                let graph = current_graph_from_state(&state);
                let transform = current_transform(&state);
                let world = transform.screen_to_world(start_x, start_y);
                match graph {
                    Some(graph) => {
                        if graph.hit_test(world.0, world.1).is_none() {
                            Some((transform.pan_x, transform.pan_y))
                        } else {
                            None
                        }
                    }
                    None => Some((transform.pan_x, transform.pan_y)),
                }
            };
            *pan_start.borrow_mut() = start;
        });
    }
    {
        let shared = shared.clone();
        let ui_area = ui.canvas_area.clone();
        let pan_start = pan_start.clone();
        drag.connect_drag_update(move |_area, offset_x, offset_y| {
            let Some((base_x, base_y)) = *pan_start.borrow() else {
                return;
            };
            {
                let mut state = shared.borrow_mut();
                state.canvas_pan = (base_x + offset_x, base_y + offset_y);
                state.canvas_needs_fit = false;
            }
            ui_area.queue_draw();
        });
    }
    {
        let pan_start = pan_start.clone();
        drag.connect_drag_end(move |_area, _, _| {
            *pan_start.borrow_mut() = None;
        });
    }
    ui.canvas_area.add_controller(drag);
}

fn install_scroll(shared: &Shared, ui: &UiRef) {
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    let shared = shared.clone();
    let area = ui.canvas_area.clone();
    scroll.connect_scroll(move |controller, dx, dy| {
        let ctrl = controller
            .current_event_state()
            .contains(gtk::gdk::ModifierType::CONTROL_MASK);
        {
            let mut state = shared.borrow_mut();
            if ctrl {
                let factor = if dy < 0.0 { 1.12 } else { 1.0 / 1.12 };
                let width = area.width().max(1) as f64;
                let height = area.height().max(1) as f64;
                let transform = CanvasTransform {
                    zoom: clamp_zoom(state.canvas_zoom),
                    pan_x: state.canvas_pan.0,
                    pan_y: state.canvas_pan.1,
                };
                let next = transform.zoom_around(factor, width / 2.0, height / 2.0);
                state.canvas_zoom = next.zoom;
                state.canvas_pan = (next.pan_x, next.pan_y);
                state.canvas_needs_fit = false;
            } else {
                state.canvas_pan.0 -= dx * 52.0;
                state.canvas_pan.1 -= dy * 52.0;
                state.canvas_needs_fit = false;
            }
        }
        area.queue_draw();
        glib::Propagation::Stop
    });
    ui.canvas_area.add_controller(scroll);
}

fn install_drop(shared: &Shared, ui: &UiRef) {
    let area = ui.canvas_area.clone();
    let target = gtk::DropTarget::new(glib::Type::STRING, gtk::gdk::DragAction::COPY);
    let shared = shared.clone();
    let ui = ui.clone();
    target.connect_drop(move |_target, value, x, y| {
        let Ok(dropped) = value.get::<String>() else {
            return false;
        };
        let drop_target = {
            let state = shared.borrow();
            let transform = current_transform(&state);
            let world = transform.screen_to_world(x, y);
            current_graph_from_state(&state).and_then(|graph| graph.drop_target(world.0, world.1))
        };
        match drop_target {
            Some(CanvasDropTarget::Field(field_id)) => {
                begin_field_drop(&shared, &ui, field_id, dropped);
                true
            }
            Some(CanvasDropTarget::ContainerHeader(container_id)) => {
                begin_container_drop(&shared, &ui, container_id, dropped);
                true
            }
            None => {
                crate::app::set_status(
                    &shared,
                    &ui,
                    "Drop a file onto a field row to replace its value, or onto a container header to add a field.",
                );
                false
            }
        }
    });
    area.add_controller(target);
}

pub fn begin_field_drop(shared: &Shared, ui: &UiRef, node_id: String, dropped: String) {
    let prepared = {
        let state = shared.borrow();
        let Some(model) = state.model.as_ref() else {
            return;
        };
        let Some(file) = state.current_file.clone() else {
            return;
        };
        let Some(node) = model.node(&node_id).cloned() else {
            return;
        };
        if !node.editable {
            let reason = node
                .descriptor
                .detail
                .clone()
                .unwrap_or_else(|| "not editable in source".to_string());
            (
                util::field_label(&node),
                None,
                format!("Field is read-only: {reason}"),
            )
        } else {
            let current = util::field_value_text(model, &node);
            let rel = util::drop_relative_path(&state.repo, &file, &dropped);
            let replacement = util::drop_replacement(&node.descriptor, &current, &rel);
            let label = util::field_label(&node);
            (label, Some((rel, replacement)), String::new())
        }
    };
    let (label, proposal, read_only) = prepared;
    let Some((rel, replacement)) = proposal else {
        crate::app::set_status(shared, ui, &read_only);
        return;
    };
    {
        let mut state = shared.borrow_mut();
        state.status = format!("Drop on {label}: proposed replacement {replacement}");
    }
    dialogs::open_drop_confirm(
        shared,
        ui,
        node_id,
        format!("{dropped} (relative path: {rel})"),
        replacement,
    );
}

pub fn begin_container_drop(shared: &Shared, ui: &UiRef, container_id: String, dropped: String) {
    let prepared = {
        let state = shared.borrow();
        let Some(file) = state.current_file.clone() else {
            return;
        };
        let Some(model) = state.model.as_ref() else {
            return;
        };
        let Some(node) = model.node(&container_id) else {
            return;
        };
        if !node.is_container() {
            return;
        }
        let rel = util::drop_relative_path(&state.repo, &file, &dropped);
        let label = util::container_title(node);
        (rel, label)
    };
    let (rel, label) = prepared;
    {
        let mut state = shared.borrow_mut();
        state.status = format!("Drop on container {label}: proposed value {rel}");
    }
    dialogs::open_add_field_dialog(shared, ui, container_id, Some(rel));
}

fn handle_double_click(shared: &Shared, ui: &UiRef, hit: &CanvasHit) {
    match hit.kind {
        CanvasHitKind::ContainerHeader => {
            {
                let mut state = shared.borrow_mut();
                crate::canvas_model::toggle_container_collapsed(&mut state.collapsed, &hit.id);
                state.status = if state.collapsed.contains(&hit.id) {
                    format!("Collapsed {}", hit.id)
                } else {
                    format!("Expanded {}", hit.id)
                };
            }
            refresh_all(shared, ui);
        }
        CanvasHitKind::Field => {
            let editable = {
                let state = shared.borrow();
                state
                    .model
                    .as_ref()
                    .and_then(|model| model.node(&hit.id))
                    .map(|node| (node.editable, util::field_label(node)))
            };
            match editable {
                Some((true, _)) => dialogs::open_field_editor(shared, ui, hit.id.clone()),
                Some((false, label)) => crate::app::set_status(
                    shared,
                    ui,
                    &format!("{label} is read-only and cannot be edited directly"),
                ),
                None => {}
            }
        }
        CanvasHitKind::Expression => {
            let field_id = {
                let state = shared.borrow();
                state.model.as_ref().and_then(|model| {
                    crate::canvas_model::find_enclosing_editable_field(model, &hit.id)
                })
            };
            match field_id {
                Some(field_id) => dialogs::open_field_editor(shared, ui, field_id),
                None => crate::app::set_status(
                    shared,
                    ui,
                    "This expression is not inside an editable field. Use Raw text for source edits.",
                ),
            }
        }
        CanvasHitKind::ContainerBody => {
            crate::app::select_node(shared, ui, &hit.id);
        }
    }
}

pub fn zoom_in(shared: &Shared, ui: &UiRef) {
    zoom_center(shared, ui, 1.15);
}

pub fn zoom_out(shared: &Shared, ui: &UiRef) {
    zoom_center(shared, ui, 1.0 / 1.15);
}

fn zoom_center(shared: &Shared, ui: &UiRef, factor: f64) {
    {
        let mut state = shared.borrow_mut();
        let width = ui.canvas_area.width().max(1) as f64;
        let height = ui.canvas_area.height().max(1) as f64;
        let transform = current_transform(&state);
        let next = transform.zoom_around(factor, width / 2.0, height / 2.0);
        state.canvas_zoom = next.zoom;
        state.canvas_pan = (next.pan_x, next.pan_y);
        state.canvas_needs_fit = false;
    }
    update_zoom_label(shared, ui);
    ui.canvas_area.queue_draw();
}

pub fn fit_view(shared: &Shared, ui: &UiRef) {
    let bounds = {
        let state = shared.borrow();
        current_graph_from_state(&state)
            .map(|graph| graph.bounds)
            .unwrap_or(crate::canvas_model::Rect::new(0.0, 0.0, 400.0, 260.0))
    };
    finish_fit(shared, ui, bounds, false);
}

pub fn initial_fit_view(shared: &Shared, ui: &UiRef) {
    let bounds = {
        let state = shared.borrow();
        current_graph_from_state(&state)
            .map(|graph| graph.bounds)
            .unwrap_or(crate::canvas_model::Rect::new(0.0, 0.0, 400.0, 260.0))
    };
    finish_fit(shared, ui, bounds, true);
}

fn finish_fit(shared: &Shared, ui: &UiRef, bounds: crate::canvas_model::Rect, initial: bool) {
    {
        let mut state = shared.borrow_mut();
        let width = ui.canvas_area.width().max(1) as f64;
        let height = ui.canvas_area.height().max(1) as f64;
        let fit = if initial {
            initial_transform(bounds, width, height, 28.0)
        } else {
            fit_transform(bounds, width, height, 28.0)
        };
        state.canvas_zoom = fit.zoom;
        state.canvas_pan = (fit.pan_x, fit.pan_y);
        state.canvas_needs_fit = false;
    }
    update_zoom_label(shared, ui);
    ui.canvas_area.queue_draw();
}

pub fn expand_all_action(shared: &Shared, ui: &UiRef) {
    {
        let mut state = shared.borrow_mut();
        crate::canvas_model::expand_all(&mut state.collapsed);
        state.status = "Expanded all containers".to_string();
    }
    refresh_all(shared, ui);
}

pub fn collapse_all_action(shared: &Shared, ui: &UiRef) {
    {
        let mut state = shared.borrow_mut();
        if let Some(model) = state.model.as_ref() {
            let model = model.clone();
            crate::canvas_model::collapse_all(&model, &mut state.collapsed);
        }
        state.status = "Collapsed all containers".to_string();
    }
    refresh_all(shared, ui);
}

pub fn set_expression_filter(shared: &Shared, ui: &UiRef, active: bool) {
    {
        let mut state = shared.borrow_mut();
        state.canvas_show_expressions = active;
        state.status = if active {
            "Showing expression nodes".to_string()
        } else {
            "Hiding leaf expression nodes".to_string()
        };
    }
    refresh_all(shared, ui);
}

pub fn update_zoom_label(shared: &Shared, ui: &UiRef) {
    let zoom = shared.borrow().canvas_zoom;
    ui.canvas_zoom_label.set_text(&format!(
        "Zoom: {}%",
        (clamp_zoom(zoom) * 100.0).round() as i32
    ));
}

fn draw_empty(cr: &gtk::cairo::Context, width: f64, height: f64, message: &str) {
    cr.set_source_rgb(BG.0, BG.1, BG.2);
    let _ = cr.paint();
    cr.set_source_rgb(MUTED.0, MUTED.1, MUTED.2);
    set_font(cr, 14.0, false, false);
    let approx = message.chars().count() as f64 * 7.2;
    cr.move_to(((width - approx) / 2.0).max(20.0), (height / 2.0).max(20.0));
    let _ = cr.show_text(message);
}

fn draw_canvas(
    cr: &gtk::cairo::Context,
    width: f64,
    height: f64,
    graph: &CanvasGraph,
    transform: &CanvasTransform,
    selected: Option<&str>,
) {
    cr.set_source_rgb(BG.0, BG.1, BG.2);
    let _ = cr.paint();

    let _ = cr.save();
    cr.translate(transform.pan_x, transform.pan_y);
    cr.scale(transform.zoom, transform.zoom);

    // Grid in world space so panning has spatial feedback.
    let (wx0, wy0) = transform.screen_to_world(0.0, 0.0);
    let (wx1, wy1) = transform.screen_to_world(width, height);
    let grid = 60.0;
    cr.set_line_width((1.0 / transform.zoom).min(1.5));
    cr.set_source_rgba(0.55, 0.62, 0.70, 0.18);
    let mut gx = (wx0 / grid).floor() * grid;
    while gx <= wx1 {
        cr.move_to(gx, wy0);
        cr.line_to(gx, wy1);
        let _ = cr.stroke();
        gx += grid;
    }
    let mut gy = (wy0 / grid).floor() * grid;
    while gy <= wy1 {
        cr.move_to(wx0, gy);
        cr.line_to(wx1, gy);
        let _ = cr.stroke();
        gy += grid;
    }

    if graph.nodes.is_empty() {
        let _ = cr.restore();
        draw_empty(
            cr,
            width,
            height,
            "This file has no drawable structural nodes. Use Raw text to edit it.",
        );
        return;
    }

    draw_edges(cr, graph);
    for node in &graph.nodes {
        match node.kind {
            CanvasNodeKind::Container => draw_container(cr, node, selected),
            CanvasNodeKind::Expression => draw_expression(cr, node, selected),
        }
    }

    let _ = cr.restore();

    draw_hints(cr, width, height);
    draw_legend(cr, width, height);
}

fn edge_color(kind: EdgeKind) -> (f64, f64, f64) {
    match kind {
        EdgeKind::Containment => (0.478, 0.525, 0.604),
        EdgeKind::FieldValue => (0.122, 0.451, 0.820),
        EdgeKind::Application => (0.549, 0.322, 0.780),
        EdgeKind::ListMembership => (0.780, 0.251, 0.420),
        EdgeKind::ImportReference => (0.851, 0.467, 0.024),
        EdgeKind::ScopeReference => (0.059, 0.545, 0.553),
    }
}

fn draw_edges(cr: &gtk::cairo::Context, graph: &CanvasGraph) {
    for edge in &graph.edges {
        let (Some(source), Some(target)) = (
            graph.edge_anchor(&edge.source),
            graph.edge_anchor(&edge.target),
        ) else {
            continue;
        };
        let (r, g, b) = edge_color(edge.kind);
        cr.set_source_rgba(r, g, b, 0.9);
        cr.set_line_width(match edge.kind {
            EdgeKind::Containment => 2.4,
            _ => 2.0,
        });
        match edge.kind {
            EdgeKind::ScopeReference => cr.set_dash(&[2.0, 3.0], 0.0),
            kind if kind.is_dashed() => cr.set_dash(&[7.0, 4.0], 0.0),
            _ => cr.set_dash(&[], 0.0),
        }
        let start_x = source.right();
        let start_y = source.center_y();
        let end_x = target.x - 2.0;
        let end_y = target.center_y();
        let reach = ((end_x - start_x).abs() / 2.0).max(42.0);
        cr.move_to(start_x, start_y);
        cr.curve_to(start_x + reach, start_y, end_x - reach, end_y, end_x, end_y);
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
        // Arrow head.
        cr.move_to(end_x, end_y);
        cr.line_to(end_x - 9.0, end_y - 4.5);
        cr.line_to(end_x - 9.0, end_y + 4.5);
        cr.close_path();
        let _ = cr.fill();
    }
}

fn draw_comments(cr: &gtk::cairo::Context, x: f64, y: f64, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    cr.set_source_rgb(COMMENT.0, COMMENT.1, COMMENT.2);
    set_font(cr, 10.5, false, true);
    for (index, line) in lines.iter().enumerate() {
        cr.move_to(x, y + 12.0 + index as f64 * 15.0);
        let _ = cr.show_text(line);
    }
}

fn draw_container(cr: &gtk::cairo::Context, node: &CanvasNode, selected: Option<&str>) {
    if !node.comment_lines.is_empty() {
        draw_comments(cr, node.rect.x + 4.0, node.rect.y, &node.comment_lines);
    }
    let card = node.card_rect;
    // Shadow.
    rounded_rect(
        cr,
        card.x + 2.0,
        card.y + 3.0,
        card.width,
        card.height,
        10.0,
    );
    cr.set_source_rgba(0.1, 0.15, 0.22, 0.10);
    let _ = cr.fill();

    let is_virtual = node.badge == "virtual";
    let fill = if is_virtual {
        (0.965, 0.945, 0.995)
    } else if node.leaf {
        (0.945, 0.972, 1.0)
    } else {
        (0.988, 0.992, 0.997)
    };
    rounded_rect(cr, card.x, card.y, card.width, card.height, 10.0);
    cr.set_source_rgb(fill.0, fill.1, fill.2);
    let _ = cr.fill_preserve();
    let border = if is_virtual {
        (0.640, 0.510, 0.820)
    } else if node.leaf {
        (0.270, 0.570, 0.820)
    } else {
        BORDER
    };
    cr.set_source_rgb(border.0, border.1, border.2);
    cr.set_line_width(1.4);
    let _ = cr.stroke();

    // Header band.
    let header = node.header_rect;
    rounded_rect(
        cr,
        header.x + 1.5,
        header.y + 1.5,
        header.width - 3.0,
        header.height - 2.0,
        8.0,
    );
    if is_virtual {
        cr.set_source_rgb(0.925, 0.890, 0.980);
    } else if node.leaf {
        cr.set_source_rgb(0.890, 0.940, 0.995);
    } else {
        cr.set_source_rgb(0.925, 0.945, 0.970);
    }
    let _ = cr.fill();

    // Collapse affordance.
    let toggle = (header.x + 10.0, header.y + 12.0, 22.0, 22.0);
    rounded_rect(cr, toggle.0, toggle.1, toggle.2, toggle.3, 5.0);
    cr.set_source_rgb(1.0, 1.0, 1.0);
    let _ = cr.fill_preserve();
    cr.set_source_rgb(border.0, border.1, border.2);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    cr.set_source_rgb(INK.0, INK.1, INK.2);
    set_font(cr, 13.0, true, false);
    cr.move_to(toggle.0 + 7.2, toggle.1 + 16.0);
    let _ = cr.show_text(if node.collapsed { "+" } else { "-" });

    // Title and subtitle.
    cr.set_source_rgb(INK.0, INK.1, INK.2);
    set_font(cr, 13.5, true, false);
    cr.move_to(header.x + 40.0, header.y + 20.0);
    let _ = cr.show_text(&truncate(&node.title, 22));
    cr.set_source_rgb(MUTED.0, MUTED.1, MUTED.2);
    set_font(cr, 10.0, false, false);
    cr.move_to(header.x + 40.0, header.y + 36.0);
    let _ = cr.show_text(&truncate(&node.subtitle, 34));

    // Right aligned badges.
    let mut badge_cursor = header.right() - 8.0;
    if !node.diagnostics.is_empty() {
        let text = format!("! {}", node.diagnostics.len());
        let w = badge_width(&text);
        draw_pill(
            cr,
            badge_cursor - w,
            header.y + 11.0,
            w,
            20.0,
            (0.99, 0.90, 0.90),
            ERROR,
            &text,
        );
        badge_cursor -= w + 5.0;
    }
    if node.leaf {
        let text = "leaf";
        let w = badge_width(text);
        draw_pill(
            cr,
            badge_cursor - w,
            header.y + 11.0,
            w,
            20.0,
            (0.86, 0.96, 0.89),
            (0.13, 0.50, 0.25),
            text,
        );
        badge_cursor -= w + 5.0;
    }
    let badge = node.badge.clone();
    let w = badge_width(&badge);
    draw_pill(
        cr,
        badge_cursor - w,
        header.y + 11.0,
        w,
        20.0,
        (0.90, 0.91, 0.95),
        MUTED,
        &badge,
    );
    if !node.comment_lines.is_empty() {
        cr.set_source_rgb(COMMENT.0, COMMENT.1, COMMENT.2);
        set_font(cr, 11.0, true, false);
        cr.move_to(header.x + 24.0 + 22.0, header.y + 19.0);
        let _ = cr.show_text("#");
    }

    if node.collapsed {
        cr.set_source_rgb(MUTED.0, MUTED.1, MUTED.2);
        set_font(cr, 10.5, false, false);
        cr.move_to(card.x + 12.0, card.y + CONTAINER_HEADER_HEIGHT + 17.0);
        let text = format!(
            "{} child item(s) hidden. Double-click header to expand.",
            node.hidden_count
        );
        let _ = cr.show_text(&truncate(&text, 48));
    } else {
        for field in &node.fields {
            draw_field(cr, field, selected == Some(field.id.as_str()));
        }
    }

    if selected == Some(node.id.as_str()) {
        draw_selected_outline(cr, card);
    }
}

fn draw_field(cr: &gtk::cairo::Context, field: &CanvasField, selected: bool) {
    let rect = field.rect;
    rounded_rect(cr, rect.x, rect.y, rect.width, rect.height, 6.0);
    if selected {
        cr.set_source_rgb(0.925, 0.960, 1.0);
    } else {
        cr.set_source_rgb(0.985, 0.990, 0.996);
    }
    let _ = cr.fill_preserve();
    if selected {
        cr.set_source_rgb(ACCENT.0, ACCENT.1, ACCENT.2);
        cr.set_line_width(2.2);
    } else {
        cr.set_source_rgb(0.860, 0.885, 0.915);
        cr.set_line_width(1.0);
    }
    let _ = cr.stroke();

    let comment_height = field.comment_lines.len() as f64 * 15.0;
    if !field.comment_lines.is_empty() {
        cr.set_source_rgb(COMMENT.0, COMMENT.1, COMMENT.2);
        set_font(cr, 9.8, false, true);
        for (index, line) in field.comment_lines.iter().enumerate() {
            cr.move_to(rect.x + 8.0, rect.y + 6.0 + 11.0 + index as f64 * 15.0);
            let _ = cr.show_text(line);
        }
    }
    let row_y = rect.y + 6.0 + comment_height + 14.0;
    cr.set_source_rgb(INK.0, INK.1, INK.2);
    set_font(cr, 11.5, true, false);
    let label = truncate(&field.label, 22);
    cr.move_to(rect.x + 8.0, row_y);
    let _ = cr.show_text(&label);
    let label_width = field.label.chars().count().min(22) as f64 * 6.2;

    let indicator = if field.editable {
        "editable"
    } else {
        "read-only"
    };
    let indicator_color = if field.editable {
        (0.13, 0.50, 0.25)
    } else {
        MUTED
    };
    cr.set_source_rgb(indicator_color.0, indicator_color.1, indicator_color.2);
    set_font(cr, 8.8, false, false);
    let indicator_width = indicator.chars().count() as f64 * 4.9;
    cr.move_to(rect.right() - 8.0 - indicator_width, row_y);
    let _ = cr.show_text(indicator);

    if field.dynamic {
        cr.set_source_rgb(WARN.0, WARN.1, WARN.2);
        set_font(cr, 8.8, true, false);
        cr.move_to(rect.x + 8.0 + label_width + 8.0, row_y);
        let _ = cr.show_text("dynamic");
    }

    // One dedicated chip line for value kind, source form, and selection policy.
    let chips_y = row_y + 3.0;
    let mut chips_cursor = rect.x + 8.0;
    let mut chips = field.chips();
    if chips.is_empty() {
        chips.push("raw".to_string());
    }
    for chip in chips.into_iter().take(3) {
        let w = badge_width(&chip);
        if chips_cursor + w > rect.right() - 8.0 {
            break;
        }
        draw_pill(
            cr,
            chips_cursor,
            chips_y,
            w,
            13.0,
            (0.92, 0.94, 0.98),
            MUTED,
            &chip,
        );
        chips_cursor += w + 4.0;
    }

    if !field.comment_lines.is_empty() {
        cr.set_source_rgb(COMMENT.0, COMMENT.1, COMMENT.2);
        set_font(cr, 9.5, true, false);
        cr.move_to(rect.right() - 14.0, rect.y + 11.0);
        let _ = cr.show_text("#");
    }
    if !field.diagnostics.is_empty() {
        cr.set_source_rgb(ERROR.0, ERROR.1, ERROR.2);
        set_font(cr, 9.5, true, false);
        cr.move_to(rect.right() - 26.0, rect.y + 11.0);
        let _ = cr.show_text("!");
    }

    // Preview value in monospace.
    cr.set_source_rgb(0.15, 0.24, 0.33);
    set_font(cr, 10.0, false, true);
    let preview_start = row_y + 13.0 + FIELD_CHIPS_HEIGHT;
    for (index, line) in field.preview_lines.iter().enumerate() {
        cr.move_to(rect.x + 8.0, preview_start + index as f64 * LINE_HEIGHT);
        let _ = cr.show_text(&truncate(line, 50));
    }
    if !field.editable {
        if let Some(reason) = &field.read_only_reason {
            cr.set_source_rgb(MUTED.0, MUTED.1, MUTED.2);
            set_font(cr, 8.5, false, false);
            cr.move_to(rect.x + 8.0, rect.bottom() - 4.0);
            let _ = cr.show_text(&truncate(reason, 44));
        }
    }
}

fn draw_expression(cr: &gtk::cairo::Context, node: &CanvasNode, selected: Option<&str>) {
    if !node.comment_lines.is_empty() {
        draw_comments(cr, node.rect.x + 4.0, node.rect.y, &node.comment_lines);
    }
    let card = node.card_rect;
    rounded_rect(cr, card.x + 2.0, card.y + 3.0, card.width, card.height, 9.0);
    cr.set_source_rgba(0.1, 0.15, 0.22, 0.08);
    let _ = cr.fill();

    let kind = node.expr_kind.as_deref().unwrap_or("expression");
    let (fill, border, badge_fill) = if node.compact_literal {
        ((0.96, 0.97, 0.98), (0.68, 0.73, 0.79), (0.90, 0.92, 0.94))
    } else if node.is_list {
        (
            (0.992, 0.945, 0.966),
            (0.780, 0.251, 0.420),
            (0.98, 0.88, 0.92),
        )
    } else if kind == "import" {
        (
            (1.0, 0.965, 0.915),
            (0.851, 0.467, 0.024),
            (0.99, 0.92, 0.82),
        )
    } else if matches!(kind, "call" | "function") {
        (
            (0.925, 0.955, 1.0),
            (0.122, 0.451, 0.820),
            (0.85, 0.91, 0.99),
        )
    } else if matches!(
        kind,
        "if" | "let" | "with" | "assert" | "binop" | "unary" | "paren"
    ) {
        (
            (0.955, 0.935, 1.0),
            (0.549, 0.322, 0.780),
            (0.90, 0.87, 0.98),
        )
    } else if matches!(kind, "ident" | "select") {
        (
            (0.915, 0.98, 0.985),
            (0.059, 0.545, 0.553),
            (0.84, 0.95, 0.96),
        )
    } else {
        ((0.970, 0.975, 0.985), BORDER, (0.92, 0.93, 0.95))
    };

    rounded_rect(cr, card.x, card.y, card.width, card.height, 9.0);
    cr.set_source_rgb(fill.0, fill.1, fill.2);
    let _ = cr.fill_preserve();
    cr.set_source_rgb(border.0, border.1, border.2);
    cr.set_line_width(1.3);
    let _ = cr.stroke();

    let badge = if node.compact_literal {
        "literal".to_string()
    } else {
        kind.to_string()
    };
    let badge_w = badge_width(&badge);
    draw_pill(
        cr,
        card.x + 8.0,
        card.y + 8.0,
        badge_w,
        18.0,
        badge_fill,
        border,
        &badge,
    );
    cr.set_source_rgb(INK.0, INK.1, INK.2);
    set_font(cr, 11.5, true, false);
    let title_x = card.x + 8.0 + badge_w + 7.0;
    cr.move_to(title_x, card.y + 21.0);
    let title_space = ((card.right() - 10.0 - title_x) / 6.4).max(4.0) as usize;
    let mut header_text = String::new();
    if !node.title.is_empty() {
        header_text.push_str(&truncate(&node.title, title_space));
    }
    if !node.subtitle.is_empty() {
        if !header_text.is_empty() {
            header_text.push_str("  ");
        }
        let used = header_text.chars().count();
        let available = title_space.saturating_sub(used);
        if available > 4 || header_text.is_empty() {
            header_text.push_str(&truncate(&node.subtitle, available.max(4)));
        }
    }
    let _ = cr.show_text(&header_text);

    if !node.diagnostics.is_empty() {
        let text = format!("! {}", node.diagnostics.len());
        let w = badge_width(&text);
        draw_pill(
            cr,
            card.right() - 8.0 - w,
            card.y + 8.0,
            w,
            18.0,
            (0.99, 0.90, 0.90),
            ERROR,
            &text,
        );
    } else if node.editable && !node.compact_literal {
        cr.set_source_rgb(0.13, 0.50, 0.25);
        set_font(cr, 8.5, false, false);
        let indicator = "edit";
        cr.move_to(
            card.right() - 8.0 - indicator.chars().count() as f64 * 4.8,
            card.y + 20.0,
        );
        let _ = cr.show_text(indicator);
    }

    cr.set_source_rgb(0.16, 0.24, 0.33);
    set_font(cr, 10.0, false, true);
    let preview_y = card.y + EXPR_HEADER_TOP + 4.0;
    for (index, line) in node.preview_lines.iter().enumerate() {
        cr.move_to(card.x + 9.0, preview_y + index as f64 * LINE_HEIGHT);
        let max_chars = ((card.width - 18.0) / 6.2).max(8.0) as usize;
        let _ = cr.show_text(&truncate(line, max_chars));
    }

    if selected == Some(node.id.as_str()) {
        draw_selected_outline(cr, card);
    }
}

const EXPR_HEADER_TOP: f64 = 30.0;

fn draw_selected_outline(cr: &gtk::cairo::Context, card: crate::canvas_model::Rect) {
    rounded_rect(
        cr,
        card.x - 2.0,
        card.y - 2.0,
        card.width + 4.0,
        card.height + 4.0,
        12.0,
    );
    cr.set_source_rgba(ACCENT.0, ACCENT.1, ACCENT.2, 0.28);
    cr.set_line_width(6.0);
    let _ = cr.stroke();
    rounded_rect(
        cr,
        card.x - 1.0,
        card.y - 1.0,
        card.width + 2.0,
        card.height + 2.0,
        11.0,
    );
    cr.set_source_rgb(ACCENT.0, ACCENT.1, ACCENT.2);
    cr.set_line_width(2.8);
    let _ = cr.stroke();
}

fn draw_hints(cr: &gtk::cairo::Context, width: f64, _height: f64) {
    let text = "Click: select   Double-click: edit field / toggle container   Drag background: pan   Wheel: scroll pan   Ctrl+wheel: zoom";
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.82);
    rounded_rect(cr, 12.0, 10.0, (width - 24.0).min(720.0), 26.0, 6.0);
    let _ = cr.fill();
    cr.set_source_rgb(MUTED.0, MUTED.1, MUTED.2);
    set_font(cr, 10.0, false, false);
    cr.move_to(22.0, 27.0);
    let _ = cr.show_text(&truncate(text, 118));
}

fn draw_legend(cr: &gtk::cairo::Context, _width: f64, height: f64) {
    let panel_w = 252.0;
    let row_h = 15.0;
    let kinds = EdgeKind::ALL;
    let panel_h = 30.0 + kinds.len() as f64 * row_h + 8.0;
    let x = 14.0;
    let y = (height - panel_h - 14.0).max(44.0);
    rounded_rect(cr, x, y, panel_w, panel_h, 8.0);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.92);
    let _ = cr.fill_preserve();
    cr.set_source_rgb(BORDER.0, BORDER.1, BORDER.2);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    cr.set_source_rgb(INK.0, INK.1, INK.2);
    set_font(cr, 10.5, true, false);
    cr.move_to(x + 10.0, y + 17.0);
    let _ = cr.show_text("Edge legend");
    for (index, kind) in kinds.iter().enumerate() {
        let row_y = y + 32.0 + index as f64 * row_h;
        let (r, g, b) = edge_color(*kind);
        cr.set_source_rgb(r, g, b);
        cr.set_line_width(2.2);
        match kind {
            EdgeKind::ImportReference => cr.set_dash(&[6.0, 3.0], 0.0),
            EdgeKind::ScopeReference => cr.set_dash(&[2.0, 3.0], 0.0),
            _ => cr.set_dash(&[], 0.0),
        }
        cr.move_to(x + 10.0, row_y - 3.0);
        cr.line_to(x + 38.0, row_y - 3.0);
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
        cr.set_source_rgb(MUTED.0, MUTED.1, MUTED.2);
        set_font(cr, 9.8, false, false);
        cr.move_to(x + 46.0, row_y);
        let _ = cr.show_text(kind.label());
    }
}

fn draw_pill(
    cr: &gtk::cairo::Context,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    fill: (f64, f64, f64),
    ink: (f64, f64, f64),
    text: &str,
) {
    rounded_rect(cr, x, y, width, height, height / 2.0);
    cr.set_source_rgb(fill.0, fill.1, fill.2);
    let _ = cr.fill();
    cr.set_source_rgb(ink.0, ink.1, ink.2);
    set_font(cr, (height * 0.52).clamp(8.0, 10.0), false, false);
    cr.move_to(x + 5.0, y + height - height * 0.28);
    let _ = cr.show_text(text);
}

fn badge_width(text: &str) -> f64 {
    (text.chars().count() as f64 * 5.5 + 10.0).max(24.0)
}

fn truncate(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    if max_chars <= 3 {
        return text.chars().take(max_chars).collect();
    }
    let mut out: String = text.chars().take(max_chars - 3).collect();
    out.push_str("...");
    out
}

fn set_font(cr: &gtk::cairo::Context, size: f64, bold: bool, mono: bool) {
    let family = if mono { "Monospace" } else { "Sans" };
    let weight = if bold {
        gtk::cairo::FontWeight::Bold
    } else {
        gtk::cairo::FontWeight::Normal
    };
    cr.select_font_face(family, gtk::cairo::FontSlant::Normal, weight);
    cr.set_font_size(size);
}

fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let radius = r.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - radius, y + radius, radius, -PI / 2.0, 0.0);
    cr.arc(x + w - radius, y + h - radius, radius, 0.0, PI / 2.0);
    cr.arc(x + radius, y + h - radius, radius, PI / 2.0, PI);
    cr.arc(x + radius, y + radius, radius, PI, 3.0 * PI / 2.0);
    cr.close_path();
}
