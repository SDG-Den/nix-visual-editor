use super::{badge, caption, card, clear_container, detail_grid, section_heading, text_label};
use crate::app::{refresh_all, UiRef};
use crate::dialogs;
use crate::state::{ActionOutcome, Shared};
use crate::views::project::render_action_result;
use gtk::prelude::*;
use gtk::Orientation;
use nve_model::ActionSpec;
use std::collections::BTreeMap;
use std::sync::mpsc;

pub fn render(shared: &Shared, ui: &UiRef) {
    clear_container(&ui.actions_box);
    let (specs, running, results, repo) = {
        let state = shared.borrow();
        (
            state.action_specs.clone(),
            state.action_running.clone(),
            state.action_results.clone(),
            state.repo.clone(),
        )
    };
    let header = gtk::Box::new(Orientation::Horizontal, 8);
    header.append(&section_heading("Actions"));
    ui.actions_box.append(&header);
    ui.actions_box.append(&caption(
        "Actions never run automatically. Mutating actions require explicit confirmation; lock_update_apply requires a successful lock_update_preview first.",
    ));

    if specs.is_empty() {
        let empty = card();
        empty.append(&caption(
            "No actions are provided by the action runner for this repository.",
        ));
        ui.actions_box.append(&empty);
        return;
    }

    let preview_ready = matches!(
        results.get("lock_update_preview"),
        Some(Ok(result)) if result.state == "success"
    );

    for spec in specs {
        render_action_card(shared, ui, &spec, &running, &results, preview_ready, &repo);
    }
}

fn call_label(spec: &ActionSpec) -> String {
    if spec.id == "lock_update_preview" {
        "Preview".to_string()
    } else {
        "Run".to_string()
    }
}

fn render_action_card(
    shared: &Shared,
    ui: &UiRef,
    spec: &ActionSpec,
    running: &Option<String>,
    results: &BTreeMap<String, ActionOutcome>,
    preview_ready: bool,
    repo: &std::path::Path,
) {
    let card_widget = card();
    card_widget.add_css_class("nve-action");
    let top = gtk::Box::new(Orientation::Horizontal, 6);
    top.append(&text_label(&spec.label, &["heading"]));
    top.append(&badge(&spec.id, None));
    if spec.mutating {
        top.append(&badge("mutating", Some("nve-warning")));
    } else {
        top.append(&badge("read-only", None));
    }
    if !spec.confirmation.trim().is_empty() && spec.confirmation != "none" {
        top.append(&badge(
            &format!("confirmation: {}", spec.confirmation),
            if spec.confirmation.eq_ignore_ascii_case("strong") {
                Some("nve-error")
            } else {
                Some("nve-warning")
            },
        ));
    }
    top.append(&badge(&format!("tool: {}", spec.tool), None));
    card_widget.append(&top);

    let effects = spec
        .effect_domains
        .iter()
        .map(|effect| {
            if effect.modes.is_empty() {
                effect.domain.clone()
            } else {
                format!("{} [{}]", effect.domain, effect.modes.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    let effects_for_dialog = effects.clone();
    let repo_display = repo.display().to_string();
    detail_grid(
        &card_widget,
        &[
            ("tool", spec.tool.clone()),
            (
                "targets",
                if spec.targets.is_empty() {
                    "-".to_string()
                } else {
                    spec.targets.join(", ")
                },
            ),
            (
                "effect_domains",
                if effects.is_empty() {
                    "none".to_string()
                } else {
                    effects
                },
            ),
            ("mutating", spec.mutating.to_string()),
            (
                "confirmation",
                if spec.confirmation.trim().is_empty() {
                    "none".to_string()
                } else {
                    spec.confirmation.clone()
                },
            ),
            (
                "evaluation_policy",
                spec.evaluation_policy.clone().unwrap_or_else(|| "-".into()),
            ),
            (
                "output_policy",
                if spec.output_policy.trim().is_empty() {
                    "-".to_string()
                } else {
                    spec.output_policy.clone()
                },
            ),
            (
                "description",
                spec.description.clone().unwrap_or_else(|| "-".into()),
            ),
            (
                "preview",
                spec.preview.clone().unwrap_or_else(|| "-".into()),
            ),
            (
                "args",
                if spec.args.is_empty() {
                    "-".to_string()
                } else {
                    spec.args.join(" ")
                },
            ),
        ],
    );

    let controls = gtk::Box::new(Orientation::Horizontal, 8);
    let is_running = running.as_deref() == Some(spec.id.as_str());
    let needs_preview = spec.id == "lock_update_apply" && !preview_ready;
    let button = gtk::Button::with_label(&call_label(spec));
    let other_running = running.is_some();
    button.set_sensitive(!is_running && !other_running && !needs_preview);
    let action_id = spec.id.clone();
    let label = spec.label.clone();
    let confirmation = spec.confirmation.clone();
    let mutating = spec.mutating;
    let tool = spec.tool.clone();
    let targets = spec.targets.join(", ");
    {
        let shared = shared.clone();
        let ui = ui.clone();
        button.connect_clicked(move |_| {
            let confirmed = mutating;
            if mutating {
                let strong = confirmation.eq_ignore_ascii_case("strong");
                let heading = if strong {
                    "Strong confirmation required"
                } else {
                    "Confirm mutating action"
                };
                let body = if strong {
                    format!(
                        "STRONG CONFIRMATION REQUIRED\n\nAction: {label} ({action_id})\nTool: {tool}\nTargets: {targets}\nEffect domains: {effects_for_dialog}\n\nThis action is marked as high-impact (destructive, host, store-cleanup, or secret-affecting). It may modify repository source, lock files, the Nix store, host configuration, network resources, or build outputs. Proceed only if you explicitly intend this change."
                    )
                } else {
                    format!(
                        "Confirm mutating action `{label}` ({action_id}).\n\nTool: {tool}\nTargets: {targets}\nEffect domains: {effects_for_dialog}\n\nThis action mutates files or state in {repo_display} and will run in a background thread. Proceed?"
                    )
                };
                let confirm_label = if action_id == "lock_update_apply" {
                    "Apply lock update".to_string()
                } else {
                    format!("Run {label}")
                };
                let shared_c = shared.clone();
                let ui_c = ui.clone();
                let id = action_id.clone();
                dialogs::confirm_dialog(
                    &ui.window,
                    heading,
                    &body,
                    &confirm_label,
                    strong,
                    None,
                    move |_| {
                        start_action(&shared_c, &ui_c, id.clone(), confirmed);
                    },
                );
            } else {
                start_action(&shared, &ui, action_id.clone(), false);
            }
        });
    }
    controls.append(&button);
    if needs_preview {
        controls.append(&caption(
            "Run lock_update_preview first; Apply is enabled after a successful preview in this session.",
        ));
    }
    if is_running {
        let spinner = gtk::Spinner::new();
        spinner.start();
        controls.append(&spinner);
        controls.append(&caption("Running in background thread…"));
    }
    card_widget.append(&controls);

    match results.get(spec.id.as_str()) {
        Some(Ok(result)) => {
            render_action_result(&card_widget, result, "Last result");
        }
        Some(Err(err)) => {
            card_widget.append(&text_label(&format!("Action error: {err}"), &["nve-error"]));
        }
        None => {
            if is_running {
                card_widget.append(&caption("Waiting for result…"));
            }
        }
    }
    ui.actions_box.append(&card_widget);
}

fn start_action(shared: &Shared, ui: &UiRef, action_id: String, confirmed: bool) {
    let runner = shared.borrow().action_runner.clone();
    let (tx, rx) = mpsc::channel();
    {
        let mut state = shared.borrow_mut();
        if state.action_running.is_some() {
            state.status = "Another action is already running".to_string();
            return;
        }
        state.action_running = Some(action_id.clone());
        state.status = format!("Running action {action_id}…");
        state.action_rx = Some(rx);
    }
    let id_thread = action_id.clone();
    std::thread::spawn(move || {
        let result = {
            let guard = crate::state::lock_runner(&runner);
            guard.run(&id_thread, confirmed)
        };
        let _ = tx.send((id_thread, result));
    });
    refresh_all(shared, ui);
}
