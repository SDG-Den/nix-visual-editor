use super::{
    append_diagnostics, attach_select, badge, caption, card, clear_container, section_heading,
    selectable_mono, text_label,
};
use crate::app::{refresh_all, UiRef};
use crate::state::{NixdMsg, Shared};
use crate::util;
use gtk::prelude::*;
use gtk::Orientation;
use nve_model::{ActionResult, DocumentModel, LockGraph, ModelNode};
use nve_tooling::{EvaluationPolicy, EvaluationRequest, EvaluationService};
use std::sync::mpsc;

pub fn render(shared: &Shared, ui: &UiRef) {
    clear_container(&ui.project_box);
    let (
        lock,
        lock_error,
        model,
        selected,
        nixd_status,
        nixd_busy,
        eval_busy,
        eval_result,
        eval_attr,
        eval_pure,
        eval_ifd,
        eval_network,
        repo,
    ) = {
        let state = shared.borrow();
        (
            state.lock.clone(),
            state.lock_error.clone(),
            state.model.clone(),
            state.selected_id.clone(),
            state.nixd_status.clone(),
            state.nixd_busy,
            state.eval_busy,
            state.eval_result.clone(),
            state.eval_attr.clone(),
            state.eval_pure,
            state.eval_ifd,
            state.eval_network,
            state.repo.clone(),
        )
    };

    render_lock_section(ui, lock.as_ref(), lock_error.as_deref());
    render_semantic_section(shared, ui, model.as_ref(), selected.as_deref());
    render_nixd_section(shared, ui, nixd_status.as_ref(), nixd_busy);
    render_eval_section(
        shared,
        ui,
        repo,
        eval_attr,
        eval_pure,
        eval_ifd,
        eval_network,
        eval_busy,
        eval_result.as_ref(),
    );
}

fn render_lock_section(ui: &UiRef, lock: Option<&LockGraph>, error: Option<&str>) {
    let card_widget = card();
    card_widget.append(&section_heading("Lock graph and freshness"));
    if let Some(error) = error {
        card_widget.append(&text_label(
            &format!("Lock graph unavailable: {error}"),
            &["nve-error"],
        ));
        ui.project_box.append(&card_widget);
        return;
    }
    let Some(lock) = lock else {
        card_widget.append(&caption("No lock graph loaded."));
        ui.project_box.append(&card_widget);
        return;
    };
    let freshness_state = if lock.freshness.state.trim().is_empty() {
        "unknown"
    } else {
        lock.freshness.state.as_str()
    };
    let freshness_card = card();
    freshness_card.append(&section_heading(&format!(
        "Lock graph and freshness: {freshness_state}"
    )));
    if lock.freshness.details.is_empty() {
        freshness_card.append(&caption("No freshness details reported."));
    } else {
        for detail in &lock.freshness.details {
            freshness_card.append(&text_label(&format!("| {detail}"), &[]));
        }
    }
    freshness_card.append(&caption(&format!(
        "version: {} | root: {} | source: {:?} | state: {:?}",
        lock.version
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".into()),
        lock.root.clone().unwrap_or_else(|| "-".into()),
        lock.meta.source,
        lock.meta.state
    )));
    if let Some(detail) = lock.meta.detail.as_ref().filter(|d| !d.is_empty()) {
        freshness_card.append(&caption(detail));
    }
    append_diagnostics(&freshness_card, &lock.diagnostics);
    ui.project_box.append(&freshness_card);

    let nodes_card = card();
    nodes_card.append(&section_heading(&format!(
        "Lock nodes ({})",
        lock.nodes.len()
    )));
    if lock.nodes.is_empty() {
        nodes_card.append(&caption("No lock nodes."));
    }
    for node in &lock.nodes {
        let node_box = gtk::Box::new(Orientation::Vertical, 3);
        node_box.add_css_class("nve-lock-node");
        node_box.set_margin_top(4);
        node_box.set_margin_bottom(4);
        let top = gtk::Box::new(Orientation::Horizontal, 6);
        top.append(&text_label(&node.label, &["heading"]));
        top.append(&badge(&node.kind, None));
        if let Some(freshness) = node.freshness.as_ref().filter(|f| !f.is_empty()) {
            top.append(&badge(
                &format!("freshness: {freshness}"),
                Some("nve-warning"),
            ));
        }
        if let Some(span) = node.source_span {
            top.append(&badge(&format!("span {}..{}", span.start, span.end), None));
        }
        node_box.append(&top);
        if !node.inputs.is_empty() {
            node_box.append(&caption(&format!("inputs: {}", node.inputs.join(", "))));
        }
        for evidence in &node.evidence {
            node_box.append(&caption(&format!("evidence: {evidence}")));
        }
        node_box.append(&caption("original:"));
        node_box.append(&selectable_mono(
            &util::format_json_bounded(node.original.as_ref(), 1500),
            &[],
        ));
        node_box.append(&caption("locked:"));
        node_box.append(&selectable_mono(
            &util::format_json_bounded(node.locked.as_ref(), 1500),
            &[],
        ));
        if let Some(detail) = node.meta.detail.as_ref().filter(|d| !d.is_empty()) {
            node_box.append(&caption(&format!("meta: {detail}")));
        }
        nodes_card.append(&node_box);
    }
    ui.project_box.append(&nodes_card);

    let edges_card = card();
    edges_card.append(&section_heading(&format!(
        "Lock edges ({})",
        lock.edges.len()
    )));
    if lock.edges.is_empty() {
        edges_card.append(&caption("No lock edges."));
    }
    for edge in &lock.edges {
        let mut text = format!("{} -{}→ {}", edge.source, edge.kind, edge.target);
        if edge.follows {
            text.push_str(" (follows)");
        }
        if let Some(label) = edge.label.as_ref().filter(|l| !l.is_empty()) {
            text.push_str(&format!(" [{label}]"));
        }
        edges_card.append(&selectable_mono(&text, &[]));
    }
    ui.project_box.append(&edges_card);
}

fn render_semantic_section(
    shared: &Shared,
    ui: &UiRef,
    model: Option<&DocumentModel>,
    selected: Option<&str>,
) {
    let card_widget = card();
    card_widget.append(&section_heading("Project semantic view (read-only)"));
    let Some(model) = model else {
        card_widget.append(&caption("No file loaded."));
        ui.project_box.append(&card_widget);
        return;
    };
    card_widget.append(&caption(&format!(
        "Current file: {} | schema version: {} | hash: {}",
        model.file,
        model.schema_version.as_deref().unwrap_or("-"),
        util::short_hash(&model.hash, 12)
    )));
    if !model.diagnostics.is_empty() {
        append_diagnostics(&card_widget, &model.diagnostics);
    }
    ui.project_box.append(&card_widget);

    let semantic = util::semantic_fields(model);
    render_semantic_group(
        shared,
        ui,
        model,
        "Flake outputs (fields under outputs)",
        &semantic.outputs,
        selected,
        "No field rows under `outputs` in this file.",
    );
    render_semantic_group(
        shared,
        ui,
        model,
        "Module options (fields under options)",
        &semantic.options,
        selected,
        "No field rows under `options` in this file.",
    );
}

#[allow(clippy::too_many_arguments)]
fn render_semantic_group(
    shared: &Shared,
    ui: &UiRef,
    model: &DocumentModel,
    title: &str,
    nodes: &[&ModelNode],
    selected: Option<&str>,
    empty_text: &str,
) {
    let card_widget = card();
    card_widget.append(&section_heading(&format!("{title} ({})", nodes.len())));
    if nodes.is_empty() {
        card_widget.append(&caption(empty_text));
    }
    for node in nodes {
        let row = gtk::Box::new(Orientation::Vertical, 2);
        row.set_margin_start(4);
        row.set_margin_top(3);
        row.set_margin_bottom(3);
        if selected == Some(node.id.as_str()) {
            row.add_css_class("nve-selected");
        }
        let top = gtk::Box::new(Orientation::Horizontal, 6);
        top.append(&text_label(&util::semantic_path(node), &["heading"]));
        top.append(&badge(
            &format!("{:?}/{:?}", node.meta.source, node.meta.state),
            None,
        ));
        if node.editable && !node.descriptor.read_only {
            top.append(&badge("editable", None));
        } else {
            top.append(&badge("read-only", Some("nve-warning")));
        }
        row.append(&top);
        let value = util::truncate_output(util::field_value_text(model, node).trim(), 260);
        if !value.is_empty() {
            row.append(&selectable_mono(&value, &[]));
        }
        if let Some(detail) = node.meta.detail.as_ref().filter(|d| !d.is_empty()) {
            row.append(&caption(detail));
        }
        append_diagnostics(&row, &node.diagnostics);
        attach_select(&row, node.id.clone(), shared, ui);
        card_widget.append(&row);
    }
    ui.project_box.append(&card_widget);
}

fn render_nixd_section(
    shared: &Shared,
    ui: &UiRef,
    status: Option<&nve_tooling::NixdStatus>,
    busy: bool,
) {
    let card_widget = card();
    card_widget.add_css_class("nve-project-nixd");
    card_widget.append(&section_heading("nixd language service"));
    match status {
        Some(status) => {
            let mut text = format!("State: {:?}", status.status.state);
            if let Some(version) = status.version.as_ref() {
                text.push_str(&format!(" | Version: {version}"));
            }
            if let Some(key) = status.status.version_key.as_ref() {
                text.push_str(&format!(" | Key: {key}"));
            }
            card_widget.append(&selectable_mono(&text, &[]));
            if let Some(detail) = status
                .detail
                .as_ref()
                .or(status.status.detail.as_ref())
                .filter(|d| !d.is_empty())
            {
                card_widget.append(&caption(detail));
            }
        }
        None => card_widget.append(&caption("nixd has not been probed yet.")),
    }
    let controls = gtk::Box::new(Orientation::Horizontal, 8);
    let probe = gtk::Button::with_label("Probe nixd");
    probe.set_sensitive(!busy);
    {
        let shared = shared.clone();
        let ui = ui.clone();
        probe.connect_clicked(move |_| {
            start_probe(&shared, &ui);
        });
    }
    controls.append(&probe);
    if busy {
        let spinner = gtk::Spinner::new();
        spinner.start();
        controls.append(&spinner);
        controls.append(&caption("Probing nixd…"));
    } else {
        controls.append(&caption(
            "Probe is explicit and runs in a background thread.",
        ));
    }
    card_widget.append(&controls);
    ui.project_box.append(&card_widget);
}

fn start_probe(shared: &Shared, ui: &UiRef) {
    let service = shared.borrow().nixd.clone();
    let (tx, rx) = mpsc::channel();
    {
        let mut state = shared.borrow_mut();
        state.nixd_busy = true;
        state.status = "Probing nixd…".to_string();
        state.nixd_rx = Some(rx);
    }
    std::thread::spawn(move || {
        let result = {
            let mut guard = crate::state::lock_nixd(&service);
            guard.probe()
        };
        let _ = tx.send(NixdMsg::Probe(Ok(result)));
    });
    refresh_all(shared, ui);
}

#[allow(clippy::too_many_arguments)]
fn render_eval_section(
    shared: &Shared,
    ui: &UiRef,
    repo: std::path::PathBuf,
    eval_attr: String,
    eval_pure: bool,
    eval_ifd: bool,
    eval_network: bool,
    eval_busy: bool,
    eval_result: Option<&Result<ActionResult, String>>,
) {
    let card_widget = card();
    card_widget.add_css_class("nve-project-eval");
    card_widget.append(&section_heading("Evaluation (explicit action only)"));
    card_widget.append(&caption(
        "Never runs automatically. Purity, IFD, and network access default to off and require explicit opt-in.",
    ));
    let attr_row = gtk::Box::new(Orientation::Horizontal, 8);
    let attr_label = caption("Attribute (optional)");
    attr_row.append(&attr_label);
    let attr_entry = gtk::Entry::new();
    attr_entry.set_placeholder_text(Some("e.g. packages.x86_64-linux.default"));
    attr_entry.set_text(&eval_attr);
    attr_entry.set_hexpand(true);
    {
        let shared = shared.clone();
        let entry_c = attr_entry.clone();
        attr_entry.connect_changed(move |_| {
            let mut state = shared.borrow_mut();
            state.eval_attr = entry_c.text().to_string();
        });
    }
    attr_row.append(&attr_entry);
    card_widget.append(&attr_row);

    let checks = gtk::Box::new(Orientation::Horizontal, 12);
    let pure = gtk::CheckButton::with_label("Pure evaluation");
    pure.set_active(eval_pure);
    let ifd = gtk::CheckButton::with_label("Allow IFD");
    ifd.set_active(eval_ifd);
    let network = gtk::CheckButton::with_label("Allow network");
    network.set_active(eval_network);
    {
        let shared = shared.clone();
        let button_c = pure.clone();
        pure.connect_toggled(move |_| {
            shared.borrow_mut().eval_pure = button_c.is_active();
        });
    }
    {
        let shared = shared.clone();
        let button_c = ifd.clone();
        ifd.connect_toggled(move |_| {
            shared.borrow_mut().eval_ifd = button_c.is_active();
        });
    }
    {
        let shared = shared.clone();
        let button_c = network.clone();
        network.connect_toggled(move |_| {
            shared.borrow_mut().eval_network = button_c.is_active();
        });
    }
    checks.append(&pure);
    checks.append(&ifd);
    checks.append(&network);
    card_widget.append(&checks);

    let controls = gtk::Box::new(Orientation::Horizontal, 8);
    let evaluate = gtk::Button::with_label("Evaluate");
    evaluate.set_sensitive(!eval_busy);
    {
        let shared = shared.clone();
        let ui = ui.clone();
        let attr_entry = attr_entry.clone();
        let pure = pure.clone();
        let ifd = ifd.clone();
        let network = network.clone();
        evaluate.connect_clicked(move |_| {
            let attr = attr_entry.text().trim().to_string();
            let pure_active = pure.is_active();
            let ifd_active = ifd.is_active();
            let network_active = network.is_active();
            {
                let mut state = shared.borrow_mut();
                state.eval_attr = attr_entry.text().to_string();
                state.eval_pure = pure_active;
                state.eval_ifd = ifd_active;
                state.eval_network = network_active;
            }
            start_evaluation(
                &shared,
                &ui,
                repo.clone(),
                if attr.is_empty() { None } else { Some(attr) },
                pure_active,
                ifd_active,
                network_active,
            );
        });
    }
    controls.append(&evaluate);
    if eval_busy {
        let spinner = gtk::Spinner::new();
        spinner.start();
        controls.append(&spinner);
        controls.append(&caption("Evaluating…"));
    }
    card_widget.append(&controls);

    if let Some(result) = eval_result {
        match result {
            Ok(result) => render_action_result(&card_widget, result, "Evaluation result"),
            Err(err) => card_widget.append(&text_label(
                &format!("Evaluation error: {err}"),
                &["nve-error"],
            )),
        }
    }
    ui.project_box.append(&card_widget);
}

fn start_evaluation(
    shared: &Shared,
    ui: &UiRef,
    root: std::path::PathBuf,
    attr: Option<String>,
    pure: bool,
    allow_ifd: bool,
    allow_network: bool,
) {
    let request = EvaluationRequest {
        root,
        attr,
        system: None,
        arguments: Vec::new(),
        policy: EvaluationPolicy {
            pure,
            allow_ifd,
            allow_network,
            store_mode: None,
            environment: Vec::new(),
        },
        timeout_ms: Some(60_000),
    };
    let (tx, rx) = mpsc::channel();
    {
        let mut state = shared.borrow_mut();
        state.eval_busy = true;
        state.eval_result = None;
        state.status = "Evaluating (explicit request)…".to_string();
        state.eval_rx = Some(rx);
    }
    std::thread::spawn(move || {
        let result = EvaluationService::new().evaluate(&request);
        let _ = tx.send(result);
    });
    refresh_all(shared, ui);
}

pub fn render_action_result(parent: &gtk::Box, result: &ActionResult, heading: &str) {
    let result_card = card();
    result_card.append(&section_heading(&format!("{heading}: {}", result.state)));
    let effects = result
        .effect_domains
        .iter()
        .map(|effect| {
            if effect.modes.is_empty() {
                effect.domain.clone()
            } else {
                format!("{} ({})", effect.domain, effect.modes.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    let mut rows = vec![
        ("action_id", result.action_id.clone()),
        ("state", result.state.clone()),
        ("allowed", result.allowed.to_string()),
        (
            "exit_code",
            result
                .exit_code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "-".into()),
        ),
        (
            "confirmation",
            if result.confirmation.is_empty() {
                "-".into()
            } else {
                result.confirmation.clone()
            },
        ),
        (
            "effect_domains",
            if effects.is_empty() {
                "-".into()
            } else {
                effects
            },
        ),
        (
            "blocked_reason",
            result.blocked_reason.clone().unwrap_or_else(|| "-".into()),
        ),
    ];
    if let Some(preview) = result.preview.as_ref().filter(|p| !p.is_empty()) {
        rows.push(("preview", util::truncate_output(preview, 4000)));
    }
    super::detail_grid(&result_card, &rows);
    if !result.stdout.is_empty() {
        result_card.append(&caption("stdout"));
        result_card.append(&selectable_mono(
            &util::truncate_output(&result.stdout, 3000),
            &[],
        ));
    }
    if !result.stderr.is_empty() {
        result_card.append(&caption("stderr"));
        let label = selectable_mono(&util::truncate_output(&result.stderr, 3000), &[]);
        label.add_css_class("nve-error");
        result_card.append(&label);
    }
    if !result.derived.is_empty() {
        result_card.append(&caption(&format!(
            "Derived values ({})",
            result.derived.len()
        )));
        for derived in &result.derived {
            let row = gtk::Box::new(Orientation::Vertical, 1);
            row.set_margin_start(6);
            let top = gtk::Box::new(Orientation::Horizontal, 6);
            top.append(&text_label(&derived.label, &["heading"]));
            top.append(&badge(
                &format!("{:?}/{:?}", derived.meta.source, derived.meta.state),
                None,
            ));
            row.append(&top);
            if !derived.value.is_empty() {
                row.append(&selectable_mono(
                    &util::truncate_output(&derived.value, 1200),
                    &[],
                ));
            }
            if let Some(detail) = derived.meta.detail.as_ref().filter(|d| !d.is_empty()) {
                row.append(&caption(detail));
            }
            result_card.append(&row);
        }
    }
    parent.append(&result_card);
}
