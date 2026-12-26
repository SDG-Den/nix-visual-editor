use nve_model::{DocumentModel, EditPreview, TextSplice};
use nve_syntax::{content_hash, parse_document};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod diff;
mod edits;
mod paths;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone)]
pub struct WorkspaceConfig {
    pub debounce_ms: u64,
    pub cache_dir: Option<PathBuf>,
    pub journal_dir: Option<PathBuf>,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            debounce_ms: 0,
            cache_dir: None,
            journal_dir: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExternalChange {
    pub file: String,
    pub kind: String,
    pub disk_hash: String,
    pub expected_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConflictInfo {
    pub file: String,
    pub expected_hash: String,
    pub disk_hash: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ViewLayout {
    pub last_file: Option<String>,
    pub last_tab: Option<String>,
    pub selected_id: Option<String>,
    pub expanded: Vec<String>,
    pub window_width: Option<i32>,
    pub window_height: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct LayoutCache {
    path: PathBuf,
    root: PathBuf,
}

impl LayoutCache {
    pub fn new(root: &Path, cache_root: Option<PathBuf>) -> Self {
        let root_path = fs::canonicalize(root).unwrap_or_else(|_| paths::normalize_abs(root));
        let base = paths::cache_base(&root_path, cache_root);
        let key = paths::sha256_hex(root_path.to_string_lossy().as_bytes());
        Self {
            path: base.join("nve").join("layout").join(format!("{key}.json")),
            root: root_path,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> ViewLayout {
        if paths::path_inside_repo(&self.path, &self.root) {
            return ViewLayout::default();
        }
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, layout: &ViewLayout) -> Result<(), String> {
        if paths::path_inside_repo(&self.path, &self.root) {
            return Err("refusing to write layout cache inside repository".to_string());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|err| format!("create cache dir: {err}"))?;
        }
        let text =
            serde_json::to_string_pretty(layout).map_err(|err| format!("layout json: {err}"))?;
        paths::atomic_write(&self.path, text.as_bytes())
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
struct Transaction {
    before_source: String,
    after_source: String,
    before_hash: String,
    after_hash: String,
    description: String,
}

#[derive(Debug, Clone)]
struct LoadedFile {
    source: String,
    model: DocumentModel,
    hash: String,
    disk_hash: String,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
}

#[derive(Debug, Clone)]
struct PendingWrite {
    content: String,
    preimage_hash: String,
    due: Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JournalRecord {
    file: String,
    preimage_hash: String,
    content: String,
}

pub struct Workspace {
    root: PathBuf,
    config: WorkspaceConfig,
    files: HashMap<String, LoadedFile>,
    pending: HashMap<String, PendingWrite>,
    conflicts: HashMap<String, ConflictInfo>,
    journal_dir: PathBuf,
}

impl Workspace {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::with_config(root, WorkspaceConfig::default())
    }

    pub fn with_config(root: impl Into<PathBuf>, config: WorkspaceConfig) -> Self {
        let root = root.into();
        let journal_dir = paths::journal_directory(&root, config.journal_dir.clone());
        Self {
            root,
            config,
            files: HashMap::new(),
            pending: HashMap::new(),
            conflicts: HashMap::new(),
            journal_dir,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config(&self) -> &WorkspaceConfig {
        &self.config
    }

    pub fn journal_dir(&self) -> &Path {
        &self.journal_dir
    }

    pub fn layout_cache(&self) -> LayoutCache {
        LayoutCache::new(&self.root, self.config.cache_dir.clone())
    }

    pub fn list_files(&mut self) -> Result<Vec<String>, String> {
        paths::list_files(&self.root)
    }

    fn load_disk_file(&self, file: &str) -> Result<LoadedFile, String> {
        if !file.ends_with(".nix") {
            return Err(format!(
                "{file} is not a Nix source file; lock and data files are handled by the lock and tooling views"
            ));
        }
        let source = paths::read_repo_source(&self.root, file)?;
        let hash = content_hash(&source);
        let model = parse_document(file, &source);
        Ok(LoadedFile {
            source,
            model,
            hash: hash.clone(),
            disk_hash: hash,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }

    pub fn model(&mut self, file: &str) -> Result<DocumentModel, String> {
        if let Some(loaded) = self.files.get(file) {
            return Ok(loaded.model.clone());
        }
        let loaded = self.load_disk_file(file)?;
        let model = loaded.model.clone();
        self.files.insert(file.to_string(), loaded);
        Ok(model)
    }

    pub fn reload(&mut self, file: &str) -> Result<DocumentModel, String> {
        let loaded = self.load_disk_file(file)?;
        let model = loaded.model.clone();
        self.pending.remove(file);
        let _ = self.remove_journal(file);
        self.conflicts.remove(file);
        self.files.insert(file.to_string(), loaded);
        Ok(model)
    }

    pub fn preview_update(
        &mut self,
        file: &str,
        source: &str,
        description: &str,
    ) -> Result<EditPreview, String> {
        let before = if let Some(loaded) = self.files.get(file) {
            loaded.source.clone()
        } else {
            paths::read_repo_source(&self.root, file)?
        };
        let base_hash = content_hash(&before);
        let diff = diff::line_diff(&before, source, file);
        let mut splices = Vec::new();
        if before != source {
            splices.push(TextSplice {
                start: 0,
                end: before.len(),
                replacement: source.to_string(),
            });
        }
        let warnings = parse_document(file, source).diagnostics;
        Ok(EditPreview {
            file: file.to_string(),
            base_hash,
            description: description.to_string(),
            before,
            after: source.to_string(),
            diff,
            splices,
            warnings,
        })
    }

    fn record_conflict(
        &mut self,
        file: &str,
        expected_hash: String,
        disk_hash: String,
        message: &str,
    ) {
        self.conflicts.insert(
            file.to_string(),
            ConflictInfo {
                file: file.to_string(),
                expected_hash,
                disk_hash,
                message: message.to_string(),
            },
        );
    }

    fn prepare_edit(&mut self, file: &str, base_hash: &str) -> Result<(), String> {
        let path = paths::safe_join(&self.root, file)?;
        if !self.files.contains_key(file) {
            let loaded = self.load_disk_file(file)?;
            if loaded.disk_hash != base_hash {
                let disk_hash = loaded.disk_hash.clone();
                self.record_conflict(
                    file,
                    base_hash.to_string(),
                    disk_hash,
                    "file changed on disk; reload before editing",
                );
                return Err("file changed on disk; reload before editing".to_string());
            }
            self.files.insert(file.to_string(), loaded);
            return Ok(());
        }
        let (loaded_hash, expected_disk_hash) = {
            let loaded = self
                .files
                .get(file)
                .ok_or_else(|| format!("file not loaded: {file}"))?;
            (loaded.hash.clone(), loaded.disk_hash.clone())
        };
        let actual = paths::disk_hash(&path);
        if actual.as_deref() != Some(expected_disk_hash.as_str()) {
            let disk_hash = actual.unwrap_or_default();
            self.record_conflict(
                file,
                expected_disk_hash,
                disk_hash,
                "file changed on disk; reload before editing",
            );
            return Err("file changed on disk; reload before editing".to_string());
        }
        if loaded_hash != base_hash {
            return Err(format!(
                "base hash mismatch for {file}: expected current hash {loaded_hash}"
            ));
        }
        Ok(())
    }

    fn journal_path(&self, file: &str) -> PathBuf {
        self.journal_dir
            .join(format!("{}.json", paths::sha256_hex(file.as_bytes())))
    }

    fn write_journal(&self, file: &str, content: &str, preimage_hash: &str) -> Result<(), String> {
        fs::create_dir_all(&self.journal_dir)
            .map_err(|err| format!("create journal dir {}: {err}", self.journal_dir.display()))?;
        let record = JournalRecord {
            file: file.to_string(),
            preimage_hash: preimage_hash.to_string(),
            content: content.to_string(),
        };
        let bytes =
            serde_json::to_vec_pretty(&record).map_err(|err| format!("journal json: {err}"))?;
        paths::atomic_write(&self.journal_path(file), &bytes)
    }

    fn remove_journal(&self, file: &str) -> Result<(), String> {
        let path = self.journal_path(file);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(format!("remove journal {}: {err}", path.display())),
        }
    }

    fn persist_content(
        &mut self,
        file: &str,
        content: &str,
        preimage_disk_hash: &str,
    ) -> Result<String, String> {
        let hash = content_hash(content);
        let target = paths::safe_join(&self.root, file)?;
        if self.config.debounce_ms == 0 {
            self.pending.remove(file);
            if hash == preimage_disk_hash {
                let _ = self.remove_journal(file);
                return Ok(preimage_disk_hash.to_string());
            }
            self.write_journal(file, content, preimage_disk_hash)?;
            paths::atomic_write(&target, content.as_bytes())?;
            let _ = self.remove_journal(file);
            Ok(hash)
        } else {
            if hash == preimage_disk_hash {
                self.pending.remove(file);
                let _ = self.remove_journal(file);
                return Ok(preimage_disk_hash.to_string());
            }
            self.write_journal(file, content, preimage_disk_hash)?;
            let due = Instant::now() + Duration::from_millis(self.config.debounce_ms);
            self.pending.insert(
                file.to_string(),
                PendingWrite {
                    content: content.to_string(),
                    preimage_hash: preimage_disk_hash.to_string(),
                    due,
                },
            );
            Ok(preimage_disk_hash.to_string())
        }
    }

    fn commit_edit(
        &mut self,
        file: &str,
        new_source: &str,
        description: &str,
    ) -> Result<DocumentModel, String> {
        let (before_source, before_hash, preimage) = {
            let loaded = self
                .files
                .get(file)
                .ok_or_else(|| format!("file not loaded: {file}"))?;
            (
                loaded.source.clone(),
                loaded.hash.clone(),
                loaded.disk_hash.clone(),
            )
        };
        if new_source == before_source {
            return Ok(self
                .files
                .get(file)
                .ok_or_else(|| format!("file not loaded: {file}"))?
                .model
                .clone());
        }
        let after_hash = content_hash(new_source);
        let model = parse_document(file, new_source);
        let new_disk_hash = self.persist_content(file, new_source, &preimage)?;
        let loaded = self
            .files
            .get_mut(file)
            .ok_or_else(|| format!("file not loaded: {file}"))?;
        loaded.undo.push(Transaction {
            before_source,
            after_source: new_source.to_string(),
            before_hash,
            after_hash: after_hash.clone(),
            description: description.to_string(),
        });
        loaded.redo.clear();
        loaded.source = new_source.to_string();
        loaded.hash = after_hash;
        loaded.disk_hash = new_disk_hash;
        loaded.model = model.clone();
        Ok(model)
    }

    fn current_source_model(&self, file: &str) -> Result<(String, DocumentModel), String> {
        let loaded = self
            .files
            .get(file)
            .ok_or_else(|| format!("file not loaded: {file}"))?;
        Ok((loaded.source.clone(), loaded.model.clone()))
    }

    pub fn edit_field(
        &mut self,
        file: &str,
        base_hash: &str,
        field_id: &str,
        replacement: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::edit_field(&source, &model, field_id, replacement)?;
        self.commit_edit(file, &updated, "edit field")
    }

    pub fn edit_raw(
        &mut self,
        file: &str,
        base_hash: &str,
        source: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (old_source, _) = self.current_source_model(file)?;
        let updated = edits::edit_raw(&old_source, source)?;
        self.commit_edit(file, &updated, "raw edit")
    }

    pub fn add_field(
        &mut self,
        file: &str,
        base_hash: &str,
        container_id: &str,
        name: &str,
        value: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::add_field(&source, &model, container_id, name, value)?;
        self.commit_edit(file, &updated, "add field")
    }

    pub fn delete_field(
        &mut self,
        file: &str,
        base_hash: &str,
        field_id: &str,
        delete_comments: bool,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::delete_field(&source, &model, field_id, delete_comments)?;
        self.commit_edit(file, &updated, "delete field")
    }

    pub fn rename_field(
        &mut self,
        file: &str,
        base_hash: &str,
        field_id: &str,
        new_name: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::rename_field(&source, &model, field_id, new_name)?;
        self.commit_edit(file, &updated, "rename field")
    }

    pub fn add_list_item(
        &mut self,
        file: &str,
        base_hash: &str,
        list_id: &str,
        value: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::add_list_item(&source, &model, list_id, value)?;
        self.commit_edit(file, &updated, "add list item")
    }

    pub fn remove_list_item(
        &mut self,
        file: &str,
        base_hash: &str,
        item_id: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::remove_list_item(&source, &model, item_id)?;
        self.commit_edit(file, &updated, "remove list item")
    }

    pub fn reorder_list_item(
        &mut self,
        file: &str,
        base_hash: &str,
        list_id: &str,
        from_index: usize,
        to_index: usize,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::reorder_list_item(&source, &model, list_id, from_index, to_index)?;
        self.commit_edit(file, &updated, "reorder list item")
    }

    pub fn set_comment(
        &mut self,
        file: &str,
        base_hash: &str,
        node_id: &str,
        comment: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::set_comment(&source, &model, node_id, comment)?;
        self.commit_edit(file, &updated, "set comment")
    }

    pub fn add_comment(
        &mut self,
        file: &str,
        base_hash: &str,
        node_id: &str,
        comment: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::add_comment(&source, &model, node_id, comment)?;
        self.commit_edit(file, &updated, "add comment")
    }

    pub fn delete_comment(
        &mut self,
        file: &str,
        base_hash: &str,
        node_id: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::delete_comment(&source, &model, node_id)?;
        self.commit_edit(file, &updated, "delete comment")
    }

    pub fn convert_flat_to_nested(
        &mut self,
        file: &str,
        base_hash: &str,
        field_id: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::convert_flat_to_nested(&source, &model, field_id)?;
        self.commit_edit(file, &updated, "convert flat to nested")
    }

    pub fn convert_nested_to_flat(
        &mut self,
        file: &str,
        base_hash: &str,
        container_id: &str,
    ) -> Result<DocumentModel, String> {
        self.prepare_edit(file, base_hash)?;
        let (source, model) = self.current_source_model(file)?;
        let updated = edits::convert_nested_to_flat(&source, &model, container_id)?;
        self.commit_edit(file, &updated, "convert nested to flat")
    }

    fn verify_loaded_disk(&mut self, file: &str) -> Result<(), String> {
        let path = paths::safe_join(&self.root, file)?;
        let expected = {
            let loaded = self
                .files
                .get(file)
                .ok_or_else(|| format!("file not loaded: {file}"))?;
            loaded.disk_hash.clone()
        };
        let actual = paths::disk_hash(&path);
        if actual.as_deref() != Some(expected.as_str()) {
            let disk_hash = actual.unwrap_or_default();
            self.record_conflict(
                file,
                expected,
                disk_hash,
                "file changed on disk; reload before editing",
            );
            return Err("file changed on disk; reload before editing".to_string());
        }
        Ok(())
    }

    pub fn undo(&mut self, file: &str) -> Result<DocumentModel, String> {
        if !self.files.contains_key(file) {
            self.model(file)?;
        }
        self.verify_loaded_disk(file)?;
        let (transaction, preimage) = {
            let loaded = self
                .files
                .get(file)
                .ok_or_else(|| format!("file not loaded: {file}"))?;
            let transaction = loaded
                .undo
                .last()
                .cloned()
                .ok_or_else(|| "nothing to undo".to_string())?;
            (transaction, loaded.disk_hash.clone())
        };
        let target = transaction.before_source.clone();
        let new_hash = content_hash(&target);
        let model = parse_document(file, &target);
        let new_disk_hash = self.persist_content(file, &target, &preimage)?;
        let loaded = self
            .files
            .get_mut(file)
            .ok_or_else(|| format!("file not loaded: {file}"))?;
        loaded.undo.pop();
        loaded.redo.push(transaction);
        loaded.source = target;
        loaded.hash = new_hash;
        loaded.disk_hash = new_disk_hash;
        loaded.model = model.clone();
        Ok(model)
    }

    pub fn redo(&mut self, file: &str) -> Result<DocumentModel, String> {
        if !self.files.contains_key(file) {
            self.model(file)?;
        }
        self.verify_loaded_disk(file)?;
        let (transaction, preimage) = {
            let loaded = self
                .files
                .get(file)
                .ok_or_else(|| format!("file not loaded: {file}"))?;
            let transaction = loaded
                .redo
                .last()
                .cloned()
                .ok_or_else(|| "nothing to redo".to_string())?;
            (transaction, loaded.disk_hash.clone())
        };
        let target = transaction.after_source.clone();
        let new_hash = content_hash(&target);
        let model = parse_document(file, &target);
        let new_disk_hash = self.persist_content(file, &target, &preimage)?;
        let loaded = self
            .files
            .get_mut(file)
            .ok_or_else(|| format!("file not loaded: {file}"))?;
        loaded.redo.pop();
        loaded.undo.push(transaction);
        loaded.source = target;
        loaded.hash = new_hash;
        loaded.disk_hash = new_disk_hash;
        loaded.model = model.clone();
        Ok(model)
    }

    fn write_pending_files(&mut self, files: Vec<String>) -> Result<Vec<String>, String> {
        let mut written = Vec::new();
        for file in files {
            let Some(pending) = self.pending.get(&file).cloned() else {
                continue;
            };
            let path = paths::safe_join(&self.root, &file)?;
            let expected = self
                .files
                .get(&file)
                .map(|loaded| loaded.disk_hash.clone())
                .unwrap_or_else(|| pending.preimage_hash.clone());
            let actual = paths::disk_hash(&path);
            if expected != pending.preimage_hash || actual.as_deref() != Some(expected.as_str()) {
                let disk_hash = actual.unwrap_or_default();
                self.record_conflict(
                    &file,
                    expected,
                    disk_hash,
                    "file changed on disk; reload before editing",
                );
                return Err("file changed on disk; reload before editing".to_string());
            }
            self.write_journal(&file, &pending.content, &pending.preimage_hash)?;
            paths::atomic_write(&path, pending.content.as_bytes())?;
            let new_hash = content_hash(&pending.content);
            let _ = self.remove_journal(&file);
            self.pending.remove(&file);
            if let Some(loaded) = self.files.get_mut(&file) {
                loaded.disk_hash = new_hash;
            }
            written.push(file);
        }
        Ok(written)
    }

    pub fn tick(&mut self) -> Result<Vec<String>, String> {
        let now = Instant::now();
        let mut files: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.due <= now)
            .map(|(file, _)| file.clone())
            .collect();
        files.sort();
        self.write_pending_files(files)
    }

    pub fn flush(&mut self) -> Result<Vec<String>, String> {
        let mut files: Vec<String> = self.pending.keys().cloned().collect();
        files.sort();
        self.write_pending_files(files)
    }

    pub fn poll_external(&mut self) -> Vec<ExternalChange> {
        let mut files: Vec<String> = self.files.keys().cloned().collect();
        files.sort();
        let mut changes = Vec::new();
        for file in files {
            let expected_hash = match self.files.get(&file) {
                Some(loaded) => loaded.disk_hash.clone(),
                None => continue,
            };
            let Ok(path) = paths::safe_join(&self.root, &file) else {
                continue;
            };
            let actual = paths::disk_hash(&path);
            match actual {
                None => {
                    let disk_hash = String::new();
                    self.conflicts.insert(
                        file.clone(),
                        ConflictInfo {
                            file: file.clone(),
                            expected_hash: expected_hash.clone(),
                            disk_hash: disk_hash.clone(),
                            message: "file deleted on disk; reload before editing".to_string(),
                        },
                    );
                    changes.push(ExternalChange {
                        file,
                        kind: "deleted".to_string(),
                        disk_hash,
                        expected_hash: Some(expected_hash),
                    });
                }
                Some(disk_hash) if disk_hash != expected_hash => {
                    self.conflicts.insert(
                        file.clone(),
                        ConflictInfo {
                            file: file.clone(),
                            expected_hash: expected_hash.clone(),
                            disk_hash: disk_hash.clone(),
                            message: "file changed on disk; reload before editing".to_string(),
                        },
                    );
                    changes.push(ExternalChange {
                        file,
                        kind: "modified".to_string(),
                        disk_hash,
                        expected_hash: Some(expected_hash),
                    });
                }
                Some(_) => {}
            }
        }
        changes
    }

    pub fn conflicts(&self) -> Vec<ConflictInfo> {
        let mut conflicts: Vec<ConflictInfo> = self.conflicts.values().cloned().collect();
        conflicts.sort_by(|left, right| left.file.cmp(&right.file));
        conflicts
    }

    pub fn pending(&self) -> Vec<String> {
        let mut pending: Vec<String> = self.pending.keys().cloned().collect();
        pending.sort();
        pending
    }

    pub fn recover_journal(&mut self) -> Result<Vec<String>, String> {
        let entries = match fs::read_dir(&self.journal_dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => {
                return Err(format!(
                    "read journal dir {}: {err}",
                    self.journal_dir.display()
                ))
            }
        };
        let mut records: Vec<(PathBuf, JournalRecord)> = Vec::new();
        for entry in entries {
            let Ok(entry) = entry else {
                continue;
            };
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(record) = serde_json::from_str::<JournalRecord>(&text) else {
                continue;
            };
            if record.file.is_empty() {
                continue;
            }
            records.push((path, record));
        }
        records.sort_by(|left, right| left.1.file.cmp(&right.1.file));
        let mut recovered = Vec::new();
        for (journal_path, record) in records {
            let Ok(target) = paths::safe_join(&self.root, &record.file) else {
                continue;
            };
            let actual = paths::disk_hash(&target);
            if actual.as_deref() == Some(record.preimage_hash.as_str()) {
                paths::atomic_write(&target, record.content.as_bytes())?;
                let _ = fs::remove_file(&journal_path);
                let new_hash = content_hash(&record.content);
                if self.files.contains_key(&record.file) {
                    let model = parse_document(&record.file, &record.content);
                    if let Some(loaded) = self.files.get_mut(&record.file) {
                        loaded.source = record.content.clone();
                        loaded.model = model;
                        loaded.hash = new_hash.clone();
                        loaded.disk_hash = new_hash;
                        loaded.undo.clear();
                        loaded.redo.clear();
                    }
                    self.pending.remove(&record.file);
                }
                self.conflicts.remove(&record.file);
                recovered.push(record.file);
            } else {
                let disk_hash = actual.unwrap_or_default();
                self.conflicts.insert(
                    record.file.clone(),
                    ConflictInfo {
                        file: record.file.clone(),
                        expected_hash: record.preimage_hash.clone(),
                        disk_hash,
                        message:
                            "journal recovery conflict: file changed on disk; reload before editing"
                                .to_string(),
                    },
                );
            }
        }
        Ok(recovered)
    }
}
