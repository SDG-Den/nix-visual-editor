use super::{
    append_comments, append_diagnostics, badge, caption, card, clear_container, detail_grid,
    section_heading, selectable_mono, text_label,
};
use crate::app::{refresh_all, set_status, UiRef};
use crate::canvas_model;
use crate::dialogs;
use crate::state::{NixdMsg, Shared};
use crate::util;
use gtk::prelude::*;
use gtk::Orientation;
use nve_model::{
    Choice, Span, CLASS_EXPRESSION, CLASS_FIELD_ROW, KIND_LITERAL_ATTRSET,
};

pub fn render(shared: &Shared, ui: &UiRef) {
    clear_container(&ui.inspector_box);
    let (model, selected_id, choices, nixd_completion, nixd_target, nixd_status) = {
        let state = shared.borrow();
        let model = state.model.clone();
        let selected_id = state.selected_id.clone();
        let choices = match (model.as_ref(), state.selected_node()) {
            (Some(model), Some(node)) => util::effective_choices(&state.schema, model, node),
            _ => Vec::new(),
        };
        (
            model,
            selected_id,
            choices,
            state.nixd_completion.clone(),
            state.nixd_completion_target.clone(),
            state.nixd_status.clone(),
        )
    };
    let header = gtk::Box::new(Orientation::Horizontal, 8);
    header.append(&section_heading("Inspector"));
    ui.inspector_box.append(&header);

    let Some(model) = model else {
        ui.inspector_box.append(&caption(
            "No file loaded. Select a file to inspect its nodes.",
        ));
        return;
    };
    ui.inspector_box.append(&caption(&format!(
        "{} | hash {}",
        model.file,
        util::short_hash(&model.hash, 12)
    )));
    if !model.diagnostics.is_empty() {
        let diag_card = card();
        diag_card.append(&section_heading("File diagnostics"));
        append_diagnostics(&diag_card, &model.diagnostics);
        ui.inspector_box.append(&diag_card);
    }

    let selected = selected_id.as_deref().and_then(|id| model.node(id));
    let Some(node) = selected else {
        ui.inspector_box.append(&caption(
            "No node selected. Click a container, field, or expression to inspect it.",
        ));
        render_nixd_status(
            shared,
            ui,
            None,
            nixd_completion.as_ref(),
            nixd_target.as_deref(),
            nixd_status.as_ref(),
        );
        return;
    };

    let node_card = card();
    node_card.append(&section_heading(&format!(
        "{} - {}",
        util::field_label(node),
        node.kind
    )));
    detail_grid(
        &node_card,
        &[
            ("id", node.id.clone()),
            ("class", node.class.clone()),
            ("kind", node.kind.clone()),
            ("name", node.name.clone().unwrap_or_else(|| "-".into())),
            ("label", node.label.clone().unwrap_or_else(|| "-".into())),
            (
                "attr_path",
                if node.attr_path.is_empty() {
                    "-".to_string()
                } else {
                    node.attr_path.join(".")
                },
            ),
            ("parent", node.parent.clone().unwrap_or_else(|| "-".into())),
            ("span", span_text(node.span)),
            ("key_span", opt_span_text(node.key_span)),
            ("value_span", opt_span_text(node.value_span)),
            ("comment_anchor", opt_span_text(node.comment_anchor)),
            ("comment_block_span", opt_span_text(node.comment_block_span)),
            (
                "scope_id",
                node.scope_id.clone().unwrap_or_else(|| "-".into()),
            ),
            (
                "value_kind",
                node.descriptor
                    .value_kind
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "source_form",
                node.descriptor
                    .source_form
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "structural_role",
                node.descriptor
                    .structural_role
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "selection_policy",
                node.descriptor
                    .selection_policy
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "validation",
                node.descriptor
                    .validation
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "ordering",
                node.descriptor
                    .ordering
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "editable",
                if node.editable { "true" } else { "false" }.to_string(),
            ),
            (
                "read_only",
                if node.descriptor.read_only {
                    "true".to_string()
                } else {
                    "false".to_string()
                },
            ),
            (
                "raw_fallback",
                if node.descriptor.raw_fallback {
                    "true".to_string()
                } else {
                    "false".to_string()
                },
            ),
            (
                "is_leaf",
                node.is_leaf
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "is_dynamic",
                if node.is_dynamic { "true" } else { "false" }.to_string(),
            ),
            (
                "tags",
                if node.tags.is_empty() {
                    "-".to_string()
                } else {
                    node.tags.join(", ")
                },
            ),
            (
                "schema_source",
                node.descriptor
                    .schema_source
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "schema_version",
                node.descriptor
                    .schema_version
                    .clone()
                    .unwrap_or_else(|| "-".into()),
            ),
            (
                "descriptor_detail",
                node.descriptor.detail.clone().unwrap_or_else(|| "-".into()),
            ),
            ("callee", node.callee.clone().unwrap_or_else(|| "-".into())),
            (
                "params",
                if node.params.is_empty() {
                    "-".to_string()
                } else {
                    node.params.join(", ")
                },
            ),
        ],
    );
    render_actions_card(shared, ui, &model, node);
    ui.inspector_box.append(&node_card);

    let comments_card = card();
    comments_card.append(&section_heading(&format!(
        "Comments ({})",
        node.comments.len()
    )));
    if node.comments.is_empty() {
        comments_card.append(&caption("No owned comments on this node."));
    } else {
        append_comments(&comments_card, &node.comments);
    }
    ui.inspector_box.append(&comments_card);

    let diag_card = card();
    diag_card.append(&section_heading(&format!(
        "Diagnostics ({})",
        node.diagnostics.len()
    )));
    if node.diagnostics.is_empty() {
        diag_card.append(&caption("No diagnostics."));
    } else {
        append_diagnostics(&diag_card, &node.diagnostics);
    }
    ui.inspector_box.append(&diag_card);

    let provenance_card = card();
    provenance_card.append(&section_heading("Provenance and state"));
    detail_grid(
        &provenance_card,
        &[
            ("source", format!("{:?}", node.meta.source)),
            ("state", format!("{:?}", node.meta.state)),
            (
                "version_key",
                node.meta.version_key.clone().unwrap_or_else(|| "-".into()),
            ),
            (
                "refresh",
                node.meta.refresh.clone().unwrap_or_else(|| "-".into()),
            ),
            (
                "detail",
                node.meta.detail.clone().unwrap_or_else(|| "-".into()),
            ),
            (
                "contributors",
                if node.meta.contributors.is_empty() {
                    "-".to_string()
                } else {
                    node.meta
                        .contributors
                        .iter()
                        .map(|contributor| {
                            format!(
                                "{} {} {}",
                                contributor.file.as_deref().unwrap_or("(current file)"),
                                span_text(contributor.span),
                                contributor.role.as_deref().unwrap_or("")
                            )
                            .trim()
                            .to_string()
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                },
            ),
        ],
    );
    ui.inspector_box.append(&provenance_card);

    let raw_card = card();
    raw_card.append(&section_heading(&format!(
        "Raw source slice ({} bytes)",
        node.span.len()
    )));
    let raw_slice = util::slice_span(&model.source, node.span);
    if raw_slice.is_empty() {
        raw_card.append(&caption("(empty span)"));
    } else {
        raw_card.append(&selectable_mono(
            &util::truncate_output(&raw_slice, 2500),
            &[],
        ));
    }
    let value_slice = util::field_value_text(&model, node);
    if !value_slice.trim().is_empty() {
        raw_card.append(&caption("Value text"));
        raw_card.append(&selectable_mono(
            &util::truncate_output(&value_slice, 1200),
            &[],
        ));
    }
    ui.inspector_box.append(&raw_card);

    let scope_card = card();
    let scope_id = node
        .scope_id
        .clone()
        .or_else(|| model.root_node().and_then(|root| root.scope_id.clone()));
    scope_card.append(&section_heading("Visible bindings"));
    match scope_id {
        Some(scope_id) => {
            let bindings = model.visible_bindings(&scope_id);
            scope_card.append(&caption(&format!(
                "Scope `{scope_id}` - {} visible binding(s), grouped by kind",
                bindings.len()
            )));
            if bindings.is_empty() {
                scope_card.append(&caption("No visible bindings."));
            }
            for (kind, items) in util::group_bindings(&bindings) {
                scope_card.append(&badge(&kind, None));
                for binding in items {
                    let mut text = binding.name.clone();
                    if let Some(detail) = binding.detail.as_ref().filter(|d| !d.is_empty()) {
                        text.push_str(&format!(" - {detail}"));
                    }
                    if let Some(span) = binding.span {
                        text.push_str(&format!(" @{}..{}", span.start, span.end));
                    }
                    let label = selectable_mono(&text, &[]);
                    label.set_margin_start(6);
                    scope_card.append(&label);
                }
            }
        }
        None => scope_card.append(&caption("No scope attached to this node.")),
    }
    ui.inspector_box.append(&scope_card);

    let choice_card = card();
    choice_card.append(&section_heading(&format!(
        "Choice list ({})",
        choices.len()
    )));
    let policy = node
        .descriptor
        .selection_policy
        .clone()
        .unwrap_or_else(|| "unspecified".into());
    choice_card.append(&caption(&format!(
        "selection_policy: {policy} | raw_fallback: {}",
        node.descriptor.raw_fallback
    )));
    if choices.is_empty() {
        choice_card.append(&caption("No schema or descriptor choices for this node."));
    } else {
        render_choices(&choice_card, &choices);
    }
    ui.inspector_box.append(&choice_card);

    render_nixd_status(
        shared,
        ui,
        Some(node.id.as_str()),
        nixd_completion.as_ref(),
        nixd_target.as_deref(),
        nixd_status.as_ref(),
    );
}

fn render_choices(parent: &gtk::Box, choices: &[Choice]) {
    for choice in choices {
        let mut text = util::choice_display(choice);
        if let Some(source) = choice.source.as_ref().filter(|s| !s.is_empty()) {
            text.push_str(&format!(" [source: {source}]"));
        }
        if let Some(version) = choice.version.as_ref().filter(|v| !v.is_empty()) {
            text.push_str(&format!(" v{version}"));
        }
        if let Some(state) = choice.state.as_ref().filter(|s| !s.is_empty()) {
            text.push_str(&format!(" ({state})"));
        }
        let label = selectable_mono(&text, &[]);
        if choice.deprecated {
            label.add_css_class("nve-warning");
        }
        parent.append(&label);
    }
}

fn start_nixd_completion(shared: &Shared, ui: &UiRef, node_id: &str) {
    let prepared = {
        let state = shared.borrow();
        let Some(model) = state.model.as_ref() else {
            return;
        };
        let Some(node) = model.node(node_id) else {
            return;
        };
        let (line, col) = util::line_col(&model.source, node.span.start);
        let file = model.file.clone();
        let target = format!("{file}:{line}:{col} ({})", util::field_label(node));
        let service = state.nixd.clone();
        (file, line, col, target, service)
    };
    let (file, line, col, target, service) = prepared;
    let (tx, rx) = std::sync::mpsc::channel();
    {
        let mut state = shared.borrow_mut();
        if state.nixd_busy {
            return;
        }
        state.nixd_busy = true;
        state.nixd_completion = None;
        state.nixd_completion_target = Some(target.clone());
        state.status = format!("Querying nixd completion for {target}");
        state.nixd_rx = Some(rx);
    }
    std::thread::spawn(move || {
        let result = {
            let mut guard = crate::state::lock_nixd(&service);
            guard.completion(&file, line, col)
        };
        let _ = tx.send(NixdMsg::Completion { target, result });
    });
    refresh_all(shared, ui);
}

fn render_nixd_status(
    shared: &Shared,
    ui: &UiRef,
    selected_id: Option<&str>,
    completion: Option<&Result<Vec<Choice>, String>>,
    target: Option<&str>,
    status: Option<&nve_tooling::NixdStatus>,
) {
    let card_widget = card();
    card_widget.append(&section_heading("nixd"));
    let busy = shared.borrow().nixd_busy;
    let controls = gtk::Box::new(Orientation::Horizontal, 6);
    let query = gtk::Button::with_label("Query nixd suggestions");
    query.set_tooltip_text(Some(
        "Request completion for the selected node span in a background thread",
    ));
    query.set_sensitive(selected_id.is_some() && !busy);
    if let Some(selected_id) = selected_id {
        let selected_id = selected_id.to_string();
        let shared = shared.clone();
        let ui = ui.clone();
        query.connect_clicked(move |_| {
            start_nixd_completion(&shared, &ui, &selected_id);
        });
    }
    controls.append(&query);
    if busy {
        let spinner = gtk::Spinner::new();
        spinner.start();
        controls.append(&spinner);
        controls.append(&caption("Querying nixd..."));
    }
    card_widget.append(&controls);
    if let Some(status) = status {
        let mut text = format!("state: {:?}", status.status.state);
        if let Some(version) = status.version.as_ref() {
            text.push_str(&format!(" | version: {version}"));
        }
        if let Some(detail) = status
            .detail
            .as_ref()
            .or(status.status.detail.as_ref())
            .filter(|detail| !detail.is_empty())
        {
            text.push_str(&format!(" | {detail}"));
        }
        card_widget.append(&caption(&text));
    } else {
        card_widget.append(&caption("nixd has not been probed yet."));
    }
    if let Some(completion) = completion {
        if let Some(target) = target {
            card_widget.append(&caption(&format!("Last completion: {target}")));
        }
        match completion {
            Ok(choices) => {
                if choices.is_empty() {
                    card_widget.append(&caption("nixd returned no choices."));
                } else {
                    render_choices(&card_widget, choices);
                }
            }
            Err(err) => {
                card_widget.append(&text_label(
                    &format!("nixd unavailable: {err}"),
                    &["nve-error"],
                ));
            }
        }
    }
    ui.inspector_box.append(&card_widget);
}

fn action_button(
    parent: &gtk::Box,
    label: &str,
    tooltip: &str,
    shared: &Shared,
    ui: &UiRef,
    on_click: impl Fn(&Shared, &UiRef) + 'static,
) {
    let button = gtk::Button::with_label(label);
    button.set_tooltip_text(Some(tooltip));
    button.set_halign(gtk::Align::Start);
    let shared = shared.clone();
    let ui = ui.clone();
    button.connect_clicked(move |_| on_click(&shared, &ui));
    parent.append(&button);
}

fn render_actions_card(
    shared: &Shared,
    ui: &UiRef,
    model: &nve_model::DocumentModel,
    node: &nve_model::ModelNode,
) {
    let card_widget = card();
    card_widget.add_css_class("nve-inspector-actions");
    card_widget.append(&section_heading("Node actions"));
    let buttons = gtk::Box::new(Orientation::Vertical, 4);
    let mut action_count = 0usize;

    if node.class == CLASS_FIELD_ROW {
        if node.editable {
            let id = node.id.clone();
            action_button(
                &buttons,
                "Edit field",
                "Open the descriptor-aware field editor",
                shared,
                ui,
                move |shared, ui| {
                    dialogs::open_field_editor(shared, ui, id.clone());
                },
            );
            action_count += 1;

            let id = node.id.clone();
            let current = node
                .name
                .clone()
                .unwrap_or_else(|| util::field_label(node));
            action_button(
                &buttons,
                "Rename",
                "Rename this field while preserving source style",
                shared,
                ui,
                move |shared, ui| {
                    dialogs::open_rename_dialog(shared, ui, id.clone(), current.clone());
                },
            );
            action_count += 1;

            let id = node.id.clone();
            let label = util::field_label(node);
            let comment_count = node.comments.len();
            action_button(
                &buttons,
                "Delete",
                "Delete this field with explicit confirmation",
                shared,
                ui,
                move |shared, ui| {
                    dialogs::open_delete_field_dialog(
                        shared,
                        ui,
                        id.clone(),
                        label.clone(),
                        comment_count,
                    );
                },
            );
            action_count += 1;

            let id = node.id.clone();
            let initial = node.comments.join("\n");
            action_button(
                &buttons,
                "Comment",
                "Edit the owned comment block above this field",
                shared,
                ui,
                move |shared, ui| {
                    dialogs::open_comment_dialog(shared, ui, id.clone(), initial.clone());
                },
            );
            action_count += 1;

            if node.attr_path.len() > 1 {
                let id = node.id.clone();
                let label = node.attr_path.join(".");
                action_button(
                    &buttons,
                    "Nest",
                    "Convert this flat attribute path into a nested attrset",
                    shared,
                    ui,
                    move |shared, ui| {
                        dialogs::open_nest_confirm(shared, ui, id.clone(), label.clone());
                    },
                );
                action_count += 1;
            }
        }
    }

    if node.is_container() {
        let id = node.id.clone();
        let collapsed = shared.borrow().collapsed.contains(&node.id);
        action_button(
            &buttons,
            if collapsed {
                "Expand container"
            } else {
                "Collapse container"
            },
            "Toggle whether this container shows its fields and children",
            shared,
            ui,
            move |shared, ui| {
                {
                    let mut state = shared.borrow_mut();
                    canvas_model::toggle_container_collapsed(&mut state.collapsed, &id);
                }
                refresh_all(shared, ui);
            },
        );
        action_count += 1;

        if node.kind == KIND_LITERAL_ATTRSET {
            let id = node.id.clone();
            action_button(
                &buttons,
                "Add field",
                "Add a new field to this literal attrset",
                shared,
                ui,
                move |shared, ui| {
                    dialogs::open_add_field_dialog(shared, ui, id.clone(), None);
                },
            );
            action_count += 1;

            if !node.attr_path.is_empty() {
                let id = node.id.clone();
                let label = node.attr_path.join(".");
                action_button(
                    &buttons,
                    "Flatten",
                    "Flatten this nested container into flat attribute paths",
                    shared,
                    ui,
                    move |shared, ui| {
                        dialogs::open_flatten_confirm(shared, ui, id.clone(), label.clone());
                    },
                );
                action_count += 1;
            }

            if !node.comments.is_empty() || node.comment_anchor.is_some() || node.editable {
                let id = node.id.clone();
                let initial = node.comments.join("\n");
                action_button(
                    &buttons,
                    "Comment",
                    "Edit the owned comment block above this container",
                    shared,
                    ui,
                    move |shared, ui| {
                        dialogs::open_comment_dialog(shared, ui, id.clone(), initial.clone());
                    },
                );
                action_count += 1;
            }
        }
    }

    if node.class == CLASS_EXPRESSION && node.kind == "list" {
        let list_id = node.id.clone();
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("New list item expression"));
        entry.set_hexpand(true);
        let add_row = gtk::Box::new(Orientation::Horizontal, 6);
        add_row.append(&entry);
        let add_button = gtk::Button::with_label("Add list item");
        add_button.set_tooltip_text(Some("Append an item to this list"));
        {
            let shared = shared.clone();
            let ui = ui.clone();
            add_button.connect_clicked(move |_| {
                let text = entry.text().trim().to_string();
                if text.is_empty() {
                    set_status(&shared, &ui, "Enter a list item expression first");
                    return;
                }
                let list_id = list_id.clone();
                super::run_workspace_edit(
                    &shared,
                    &ui,
                    "Added list item",
                    move |ws, file, hash| ws.add_list_item(file, hash, &list_id, &text),
                );
            });
        }
        add_row.append(&add_button);
        buttons.append(&add_row);
        action_count += 1;
    }

    if let Some((list_id, index, count)) = util::list_element_context(model, &node.id) {
        let move_list = list_id.clone();
        action_button(
            &buttons,
            "Move list item up",
            "Reorder this element earlier in its list",
            shared,
            ui,
            move |shared, ui| {
                if index == 0 {
                    return;
                }
                let list_id = move_list.clone();
                super::run_workspace_edit(
                    shared,
                    ui,
                    "Reordered list item",
                    move |ws, file, hash| {
                        ws.reorder_list_item(file, hash, &list_id, index, index - 1)
                    },
                );
            },
        );
        action_count += 1;

        let move_list = list_id.clone();
        action_button(
            &buttons,
            "Move list item down",
            "Reorder this element later in its list",
            shared,
            ui,
            move |shared, ui| {
                if index + 1 >= count {
                    return;
                }
                let list_id = move_list.clone();
                super::run_workspace_edit(
                    shared,
                    ui,
                    "Reordered list item",
                    move |ws, file, hash| {
                        ws.reorder_list_item(file, hash, &list_id, index, index + 1)
                    },
                );
            },
        );
        action_count += 1;

        let item_id = node.id.clone();
        action_button(
            &buttons,
            "Remove list item",
            "Remove this element from its list",
            shared,
            ui,
            move |shared, ui| {
                let item_id = item_id.clone();
                super::run_workspace_edit(
                    shared,
                    ui,
                    "Removed list item",
                    move |ws, file, hash| ws.remove_list_item(file, hash, &item_id),
                );
            },
        );
        action_count += 1;
        buttons.append(&caption(&format!(
            "List {list_id}: element {} of {}",
            index + 1,
            count
        )));
    }

    if node.class == CLASS_EXPRESSION && node.kind != "list" {
        if let Some(field_id) = canvas_model::find_enclosing_editable_field(model, &node.id) {
            action_button(
                &buttons,
                "Edit enclosing field",
                "Open the field editor for the field containing this expression",
                shared,
                ui,
                move |shared, ui| {
                    dialogs::open_field_editor(shared, ui, field_id.clone());
                },
            );
            action_count += 1;
        }
        if node.editable || node.comment_anchor.is_some() || !node.comments.is_empty() {
            let id = node.id.clone();
            let initial = node.comments.join("\n");
            action_button(
                &buttons,
                "Comment",
                "Edit the owned comment block above this expression",
                shared,
                ui,
                move |shared, ui| {
                    dialogs::open_comment_dialog(shared, ui, id.clone(), initial.clone());
                },
            );
            action_count += 1;
        }
    }

    if action_count == 0 {
        card_widget.append(&caption("No direct actions are available for this node."));
    } else {
        card_widget.append(&buttons);
    }
    ui.inspector_box.append(&card_widget);
}

fn span_text(span: Span) -> String {
    format!("{}..{}", span.start, span.end)
}

fn opt_span_text(span: Option<Span>) -> String {
    span.map(span_text).unwrap_or_else(|| "-".to_string())
}
