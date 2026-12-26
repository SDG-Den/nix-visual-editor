use crate::raw_support::CompletionSlot;
use crate::util;
use nve_edit::{ConflictInfo, ExternalChange, LayoutCache, ViewLayout, Workspace, WorkspaceConfig};
use nve_model::{
    ActionResult, ActionSpec, Choice, DocumentModel, FactState, FileOverview, LockGraph, ModelNode,
    CLASS_CONTAINER,
};
use nve_tooling::{
    ActionRunner, EvaluationService, NixdDiagnostic, NixdService, NixdStatus, SchemaRuntime,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

pub type Shared = Rc<RefCell<AppState>>;
pub type ActionOutcome = Result<ActionResult, String>;

pub enum NixdMsg {
    Probe(Result<NixdStatus, String>),
    Completion {
        target: String,
        result: Result<Vec<Choice>, String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawNixdError {
    pub state: String,
    pub message: String,
}

impl RawNixdError {
    pub fn from_status(status: &NixdStatus, message: impl Into<String>) -> Self {
        let message = message.into();
        let unavailable = status.status.state == FactState::Unavailable
            || message.to_ascii_lowercase().contains("not found");
        Self {
            state: if unavailable {
                "unavailable".to_string()
            } else {
                "error".to_string()
            },
            message,
        }
    }

    pub fn state_label(&self) -> &'static str {
        if self.state == "unavailable" {
            "Unavailable"
        } else {
            "Error"
        }
    }
}

pub type RawNixdResult<T> = Result<T, RawNixdError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCompletionContext {
    pub file: String,
    pub base_hash: String,
    pub slot: CompletionSlot,
}

pub enum RawNixdMsg {
    Diagnostics {
        file: String,
        base_hash: String,
        result: RawNixdResult<Vec<NixdDiagnostic>>,
    },
    Completion {
        file: String,
        base_hash: String,
        byte_offset: usize,
        result: RawNixdResult<Vec<Choice>>,
    },
    Hover {
        file: String,
        base_hash: String,
        byte_offset: usize,
        result: RawNixdResult<Option<String>>,
    },
}

pub const EDITOR_TABS: [&str; 2] = ["Canvas", "Raw text"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Editor,
    Overview,
    Project,
    Actions,
}

impl Section {
    #[allow(dead_code)]
    pub const ALL: [Section; 4] = [
        Section::Editor,
        Section::Overview,
        Section::Project,
        Section::Actions,
    ];

    pub fn stack_name(self) -> &'static str {
        match self {
            Section::Editor => "editor",
            Section::Overview => "overview",
            Section::Project => "project",
            Section::Actions => "actions",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Section::Editor => "Editor",
            Section::Overview => "Overview",
            Section::Project => "Project",
            Section::Actions => "Actions",
        }
    }

    pub fn from_stack_name(name: &str) -> Option<Self> {
        match name {
            "editor" => Some(Section::Editor),
            "overview" => Some(Section::Overview),
            "project" => Some(Section::Project),
            "actions" => Some(Section::Actions),
            _ => None,
        }
    }
}

pub struct AppState {
    pub repo: PathBuf,
    pub workspace: Workspace,
    pub schema: SchemaRuntime,
    pub action_runner: Arc<Mutex<ActionRunner>>,
    pub nixd: Arc<Mutex<NixdService>>,
    pub _evaluation: EvaluationService,
    pub layout_cache: LayoutCache,
    pub files: Vec<String>,
    pub current_file: Option<String>,
    pub model: Option<DocumentModel>,
    pub overview: Option<FileOverview>,
    pub overview_error: Option<String>,
    pub lock: Option<LockGraph>,
    pub lock_error: Option<String>,
    pub selected_id: Option<String>,
    pub active_section: Section,
    pub active_tab: String,
    pub canvas_zoom: f64,
    pub canvas_pan: (f64, f64),
    pub canvas_show_expressions: bool,
    pub canvas_needs_fit: bool,
    pub status: String,
    pub conflicts: Vec<ConflictInfo>,
    pub external_events: Vec<ExternalChange>,
    pub action_specs: Vec<ActionSpec>,
    pub action_running: Option<String>,
    pub action_results: BTreeMap<String, ActionOutcome>,
    pub action_rx: Option<Receiver<(String, ActionOutcome)>>,
    pub nixd_status: Option<NixdStatus>,
    pub nixd_busy: bool,
    pub nixd_completion: Option<Result<Vec<Choice>, String>>,
    pub nixd_completion_target: Option<String>,
    pub nixd_rx: Option<Receiver<NixdMsg>>,
    pub raw_nixd_rx: Option<Receiver<RawNixdMsg>>,
    pub raw_diag_busy: bool,
    pub raw_completion_busy: bool,
    pub raw_hover_busy: bool,
    pub raw_diag_result: Option<RawNixdResult<Vec<NixdDiagnostic>>>,
    pub raw_completion_result: Option<RawNixdResult<Vec<Choice>>>,
    pub raw_completion_context: Option<RawCompletionContext>,
    pub raw_hover_result: Option<RawNixdResult<Option<String>>>,
    pub eval_busy: bool,
    pub eval_result: Option<Result<ActionResult, String>>,
    pub eval_attr: String,
    pub eval_pure: bool,
    pub eval_ifd: bool,
    pub eval_network: bool,
    pub eval_rx: Option<Receiver<Result<ActionResult, String>>>,
    pub overview_filters: BTreeMap<String, bool>,
    pub overview_focus: bool,
    pub collapsed: HashSet<String>,
    pub raw_loaded_file: Option<String>,
    pub raw_loaded_hash: Option<String>,
    pub raw_last_reveal: Option<(String, String)>,
    pub layout: ViewLayout,
}

impl AppState {
    pub fn new(repo: PathBuf) -> Result<Self, String> {
        let metadata = std::fs::metadata(&repo)
            .map_err(|err| format!("cannot access repository {}: {err}", repo.display()))?;
        if !metadata.is_dir() {
            return Err(format!(
                "repository path is not a directory: {}",
                repo.display()
            ));
        }
        let repo = std::fs::canonicalize(&repo).unwrap_or(repo);
        let cache_base = std::env::var_os("XDG_CACHE_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("nve-cache"));
        let cache_dir = cache_base.join("nve");
        let journal_dir = cache_dir.join("journal");
        let workspace_config = WorkspaceConfig {
            debounce_ms: 200,
            cache_dir: Some(cache_base.clone()),
            journal_dir: Some(journal_dir),
        };
        let mut workspace = Workspace::with_config(repo.clone(), workspace_config);
        let mut status = String::new();

        let recovered = match workspace.recover_journal() {
            Ok(files) => files,
            Err(err) => {
                status = format!("Journal recovery warning: {err}");
                Vec::new()
            }
        };
        let recovered_note = if !recovered.is_empty() {
            let note = format!("Recovered pending edits: {}", recovered.join(", "));
            status = note.clone();
            Some(note)
        } else {
            None
        };

        let files = match workspace.list_files() {
            Ok(files) => util::filter_nix_files(files),
            Err(err) => {
                status = format!("File list error: {err}");
                Vec::new()
            }
        };

        let action_runner = Arc::new(Mutex::new(ActionRunner::new(repo.clone())));
        let action_specs = lock_runner(&action_runner).specs();
        let nixd = Arc::new(Mutex::new(NixdService::new(repo.clone())));
        let layout_cache = LayoutCache::new(&repo, Some(cache_base));
        let layout = layout_cache.load();
        let active_tab = util::normalize_editor_tab(layout.last_tab.as_deref()).to_string();
        let mut overview_filters = BTreeMap::new();
        for kind in util::OVERVIEW_EDGE_KINDS {
            overview_filters.insert(kind.to_string(), true);
        }

        let mut state = Self {
            repo,
            workspace,
            schema: SchemaRuntime::load_builtin(),
            action_runner,
            nixd,
            _evaluation: EvaluationService::new(),
            layout_cache,
            files,
            current_file: None,
            model: None,
            overview: None,
            overview_error: None,
            lock: None,
            lock_error: None,
            selected_id: None,
            active_section: Section::Editor,
            active_tab,
            canvas_zoom: 1.0,
            canvas_pan: (24.0, 24.0),
            canvas_show_expressions: true,
            canvas_needs_fit: true,
            status,
            conflicts: Vec::new(),
            external_events: Vec::new(),
            action_specs,
            action_running: None,
            action_results: BTreeMap::new(),
            action_rx: None,
            nixd_status: None,
            nixd_busy: false,
            nixd_completion: None,
            nixd_completion_target: None,
            nixd_rx: None,
            raw_nixd_rx: None,
            raw_diag_busy: false,
            raw_completion_busy: false,
            raw_hover_busy: false,
            raw_diag_result: None,
            raw_completion_result: None,
            raw_completion_context: None,
            raw_hover_result: None,
            eval_busy: false,
            eval_result: None,
            eval_attr: String::new(),
            eval_pure: false,
            eval_ifd: false,
            eval_network: false,
            eval_rx: None,
            overview_filters,
            overview_focus: false,
            collapsed: HashSet::new(),
            raw_loaded_file: None,
            raw_loaded_hash: None,
            raw_last_reveal: None,
            layout,
        };
        state.load_overview();
        state.load_lock();

        let preferred_file = state
            .layout
            .last_file
            .clone()
            .filter(|file| state.files.iter().any(|existing| existing == file))
            .or_else(|| {
                if state.files.iter().any(|file| file == "flake.nix") {
                    Some("flake.nix".to_string())
                } else {
                    state.files.first().cloned()
                }
            });
        let preferred_selected = state.layout.selected_id.clone();
        // Must be captured before loading a file, because loading records the
        // current file in the in-memory layout.
        let saved_layout = state.layout.last_file.is_some()
            || state.layout.selected_id.is_some()
            || !state.layout.expanded.is_empty();
        let saved_expanded: HashSet<String> = state.layout.expanded.iter().cloned().collect();
        if let Some(file) = preferred_file {
            state.load_file_with_selection(&file, preferred_selected.as_deref());
            if let Some(note) = recovered_note {
                state.status = format!("{note} - {}", state.status);
            }
            if saved_layout {
                if let Some(model) = state.model.as_ref() {
                    let container_ids: Vec<String> = model
                        .nodes
                        .iter()
                        .filter(|node| node.class == CLASS_CONTAINER)
                        .map(|node| node.id.clone())
                        .collect();
                    for id in container_ids {
                        if !saved_expanded.contains(&id) {
                            state.collapsed.insert(id);
                        }
                    }
                }
            }
        } else if state.status.is_empty() {
            state.status = "No Nix files found in repository".to_string();
        }
        if state.status.is_empty() {
            state.status = "Ready".to_string();
        }
        Ok(state)
    }

    pub fn load_overview(&mut self) {
        match nve_tooling::file_overview(&self.repo) {
            Ok(overview) => {
                self.overview = Some(overview);
                self.overview_error = None;
            }
            Err(err) => {
                self.overview = None;
                self.overview_error = Some(err);
            }
        }
    }

    pub fn load_lock(&mut self) {
        match nve_tooling::lock_graph(&self.repo) {
            Ok(graph) => {
                self.lock = Some(graph);
                self.lock_error = None;
            }
            Err(err) => {
                self.lock = None;
                self.lock_error = Some(err);
            }
        }
    }

    pub fn load_action_specs(&mut self) {
        self.action_specs = lock_runner(&self.action_runner).specs();
    }

    pub fn reset_project_data(&mut self) {
        self.overview = None;
        self.overview_error = None;
        self.lock = None;
        self.lock_error = None;
        self.load_overview();
        self.load_lock();
    }

    pub fn default_selected_id(model: &DocumentModel) -> Option<String> {
        if model.node(&model.root).is_some() {
            Some(model.root.clone())
        } else {
            model.nodes.first().map(|node| node.id.clone())
        }
    }

    pub fn raw_nixd_busy(&self) -> bool {
        self.raw_diag_busy || self.raw_completion_busy || self.raw_hover_busy
    }

    pub fn clear_raw_nixd_results(&mut self) {
        self.raw_diag_result = None;
        self.raw_completion_result = None;
        self.raw_completion_context = None;
        self.raw_hover_result = None;
    }

    pub fn load_file_with_selection(&mut self, file: &str, preferred_selected: Option<&str>) {
        if !util::is_nix_source(file) {
            self.status =
                format!("Refusing to load non-Nix file {file}; only .nix files open in the editor");
            return;
        }
        self.clear_raw_nixd_results();
        match self.workspace.model(file) {
            Ok(mut model) => {
                self.schema.enrich(&mut model);
                self.selected_id = preferred_selected
                    .filter(|id| model.node(id).is_some())
                    .map(str::to_string)
                    .or_else(|| Self::default_selected_id(&model));
                self.current_file = Some(file.to_string());
                self.layout.last_file = Some(file.to_string());
                self.raw_last_reveal = None;
                self.canvas_needs_fit = true;
                self.status = format!("Loaded {file}");
                self.model = Some(model);
            }
            Err(err) => {
                self.current_file = Some(file.to_string());
                self.model = None;
                self.selected_id = None;
                self.status = format!("Failed to load {file}: {err}");
            }
        }
    }

    pub fn load_file(&mut self, file: &str) {
        self.load_file_with_selection(file, None);
    }

    /// Applies the result of an edit. Returns `Some(error)` when the edit failed.
    pub fn apply_edit_result(
        &mut self,
        file: &str,
        result: Result<DocumentModel, String>,
        success_msg: &str,
    ) -> Option<String> {
        match result {
            Ok(mut model) => {
                self.schema.enrich(&mut model);
                let keep_selected = self
                    .selected_id
                    .as_deref()
                    .filter(|id| model.node(id).is_some())
                    .map(str::to_string);
                self.selected_id = keep_selected.or_else(|| Self::default_selected_id(&model));
                self.current_file = Some(file.to_string());
                self.layout.last_file = Some(file.to_string());
                self.model = Some(model);
                self.clear_raw_nixd_results();
                self.status = success_msg.to_string();
                None
            }
            Err(err) => {
                let lower = err.to_ascii_lowercase();
                if lower.contains("changed on disk") {
                    let expected_hash = self
                        .model
                        .as_ref()
                        .map(|model| model.hash.clone())
                        .unwrap_or_default();
                    if !self
                        .conflicts
                        .iter()
                        .any(|conflict| conflict.file == file && conflict.message == err)
                    {
                        self.conflicts.push(ConflictInfo {
                            file: file.to_string(),
                            expected_hash,
                            disk_hash: String::new(),
                            message: err.clone(),
                        });
                    }
                    self.status = format!("Conflict in {file}: {err}");
                } else {
                    self.status = format!("Error: {err}");
                }
                Some(err)
            }
        }
    }

    pub fn reload_current_file(&mut self) -> Result<String, String> {
        let Some(file) = self.current_file.clone() else {
            return Err("No file loaded".to_string());
        };
        if !util::is_nix_source(&file) {
            return Err(format!("Refusing to reload non-Nix file {file}"));
        }
        let result = self.workspace.reload(&file);
        match result {
            Ok(mut model) => {
                self.schema.enrich(&mut model);
                self.selected_id = self
                    .selected_id
                    .as_deref()
                    .filter(|id| model.node(id).is_some())
                    .map(str::to_string)
                    .or_else(|| Self::default_selected_id(&model));
                self.model = Some(model);
                self.conflicts.retain(|conflict| conflict.file != file);
                self.external_events.retain(|event| event.file != file);
                self.raw_last_reveal = None;
                self.clear_raw_nixd_results();
                self.status = format!("Reloaded {file}");
                Ok(file)
            }
            Err(err) => {
                self.status = format!("Reload failed: {err}");
                Err(err)
            }
        }
    }

    pub fn reload_repo(&mut self) {
        match self.workspace.list_files() {
            Ok(files) => self.files = util::filter_nix_files(files),
            Err(err) => {
                self.status = format!("File list error: {err}");
            }
        }
        self.load_action_specs();
        self.reset_project_data();
        let target = self
            .current_file
            .clone()
            .filter(|file| {
                util::is_nix_source(file) && self.files.iter().any(|existing| existing == file)
            })
            .or_else(|| {
                if self.files.iter().any(|file| file == "flake.nix") {
                    Some("flake.nix".to_string())
                } else {
                    self.files.first().cloned()
                }
            });
        if let Some(file) = target {
            let preferred = self.selected_id.clone();
            self.load_file_with_selection(&file, preferred.as_deref());
        } else {
            self.current_file = None;
            self.model = None;
            self.selected_id = None;
            self.clear_raw_nixd_results();
        }
        self.status = "Reloaded repository".to_string();
    }

    pub fn selected_node(&self) -> Option<&ModelNode> {
        let model = self.model.as_ref()?;
        let id = self.selected_id.as_deref()?;
        model.node(id)
    }

    pub fn current_choices(&self, node: &ModelNode) -> Vec<Choice> {
        match self.model.as_ref() {
            Some(model) => util::effective_choices(&self.schema, model, node),
            None => node.descriptor.choices.clone(),
        }
    }

    pub fn layout_snapshot(&self, width: i32, height: i32) -> ViewLayout {
        let mut expanded: Vec<String> = Vec::new();
        if let Some(model) = self.model.as_ref() {
            for node in &model.nodes {
                if node.class == CLASS_CONTAINER && !self.collapsed.contains(&node.id) {
                    expanded.push(node.id.clone());
                }
            }
        }
        ViewLayout {
            last_file: self.current_file.clone(),
            last_tab: Some(util::normalize_editor_tab(Some(self.active_tab.as_str())).to_string()),
            selected_id: self.selected_id.clone(),
            expanded,
            window_width: Some(width),
            window_height: Some(height),
        }
    }

    pub fn save_layout(&mut self, width: i32, height: i32) {
        let snapshot = self.layout_snapshot(width, height);
        let _ = self.layout_cache.save(&snapshot);
        self.layout = snapshot;
    }

    pub fn banner_message(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        for conflict in &self.conflicts {
            let message = if conflict.message.trim().is_empty() {
                format!("{} changed on disk", conflict.file)
            } else {
                format!("{}: {}", conflict.file, conflict.message)
            };
            parts.push(format!("Conflict - {message}"));
        }
        for event in &self.external_events {
            let kind = if event.kind.trim().is_empty() {
                "modified".to_string()
            } else {
                event.kind.clone()
            };
            parts.push(format!("External {}: {}", kind, event.file));
        }
        if parts.is_empty() {
            None
        } else {
            Some(format!(
                "{} - reload to reconcile (external changes are never overwritten automatically)",
                parts.join(" | ")
            ))
        }
    }
}

pub fn lock_runner(handle: &Arc<Mutex<ActionRunner>>) -> std::sync::MutexGuard<'_, ActionRunner> {
    handle.lock().unwrap_or_else(|poison| poison.into_inner())
}

pub fn lock_nixd(handle: &Arc<Mutex<NixdService>>) -> std::sync::MutexGuard<'_, NixdService> {
    handle.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_level_sections_round_trip_through_stack_names() {
        assert_eq!(Section::default(), Section::Editor);
        assert_eq!(Section::ALL.len(), 4);
        for section in Section::ALL {
            assert_eq!(
                Section::from_stack_name(section.stack_name()),
                Some(section)
            );
            assert!(!section.label().is_empty());
        }
        assert_eq!(Section::from_stack_name("unknown"), None);
        assert_eq!(EDITOR_TABS, ["Canvas", "Raw text"]);
    }

    #[test]
    fn section_names_are_independent_of_the_current_file() {
        // Stack names encode top-level product sections, not files or per-file tabs.
        let names: Vec<&str> = Section::ALL
            .iter()
            .map(|section| section.stack_name())
            .collect();
        assert_eq!(names, vec!["editor", "overview", "project", "actions"]);
        assert!(!names.contains(&"flake.lock"));
        assert_eq!(Section::from_stack_name("project"), Some(Section::Project));
    }

    #[test]
    fn raw_nixd_errors_report_unavailable_and_error_states() {
        let mut status = NixdStatus::default();
        status.status.state = FactState::Unavailable;
        let unavailable = RawNixdError::from_status(&status, "nixd not found: no such file");
        assert_eq!(unavailable.state, "unavailable");
        assert_eq!(unavailable.state_label(), "Unavailable");

        status.status.state = FactState::Error;
        let error = RawNixdError::from_status(&status, "nixd timed out");
        assert_eq!(error.state, "error");
        assert_eq!(error.state_label(), "Error");
        assert_ne!(unavailable, error);
    }
}
