use nve_model::{Choice, FactState, FactStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(10);
const COMPLETION_TIMEOUT: Duration = Duration::from_secs(10);
const DIAGNOSTICS_TIMEOUT: Duration = Duration::from_secs(12);
const HOVER_TIMEOUT: Duration = Duration::from_secs(10);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Default)]
pub struct NixdService {
    pub root: PathBuf,
    pub status: NixdStatus,
}

#[derive(Debug, Clone, Default)]
pub struct NixdStatus {
    pub status: FactStatus,
    pub version: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct NixdDiagnostic {
    pub start: usize,
    pub end: usize,
    pub severity: String,
    pub message: String,
    #[serde(default)]
    pub source: Option<String>,
}

impl NixdService {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            status: NixdStatus::default(),
        }
    }

    pub fn probe(&mut self) -> NixdStatus {
        self.status = NixdStatus {
            status: FactStatus {
                state: FactState::Loading,
                detail: Some("probing nixd".to_string()),
                version_key: None,
            },
            version: None,
            detail: Some("probing nixd".to_string()),
        };
        let output = Command::new("nixd")
            .arg("--version")
            .stdin(Stdio::null())
            .output();
        let status = match output {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => NixdStatus {
                status: FactStatus {
                    state: FactState::Unavailable,
                    detail: Some(format!("nixd not found: {err}")),
                    version_key: None,
                },
                version: None,
                detail: Some(format!("nixd not found: {err}")),
            },
            Err(err) => {
                let detail = format!("failed to run nixd --version: {err}");
                NixdStatus {
                    status: FactStatus {
                        state: FactState::Error,
                        detail: Some(detail.clone()),
                        version_key: None,
                    },
                    version: None,
                    detail: Some(detail),
                }
            }
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let combined = if stdout.is_empty() { stderr } else { stdout };
                let version = combined
                    .lines()
                    .next()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(ToString::to_string);
                if output.status.success() {
                    let detail = version
                        .clone()
                        .unwrap_or_else(|| "nixd available".to_string());
                    NixdStatus {
                        status: FactStatus {
                            state: FactState::Ready,
                            detail: Some(detail.clone()),
                            version_key: version.clone(),
                        },
                        version,
                        detail: Some(detail),
                    }
                } else {
                    let detail = format!(
                        "nixd --version exited with {:?}: {}",
                        output.status.code(),
                        combined
                    );
                    NixdStatus {
                        status: FactStatus {
                            state: FactState::Error,
                            detail: Some(detail.clone()),
                            version_key: None,
                        },
                        version: None,
                        detail: Some(detail),
                    }
                }
            }
        };
        self.status = status.clone();
        status
    }

    /// Requests completion at a source position.
    ///
    /// Legacy UI-compatible semantics: `line` is 1-based and `col` is a
    /// 0-based byte offset within that line, as produced by the UI `line_col`
    /// helper from source spans. The position is converted to an LSP 0-based
    /// line and UTF-16 code-unit character offset using the file source and
    /// safely clamped.
    pub fn completion(&mut self, file: &str, line: u32, col: u32) -> Result<Vec<Choice>, String> {
        self.begin_loading();
        let file_path = self.root.join(file);
        let content = match std::fs::read_to_string(&file_path) {
            Ok(content) => content,
            Err(err) => {
                let detail = format!("read {}: {err}", file_path.display());
                self.set_error(FactState::Error, detail.clone());
                return Err(detail);
            }
        };

        let mut client = match self.spawn_client() {
            Ok(client) => client,
            Err(err) => return Err(err),
        };

        let root_abs = self
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.root.clone());
        let root_uri = format!("file://{}", root_abs.display());
        let file_abs = file_path
            .canonicalize()
            .unwrap_or_else(|_| root_abs.join(file));
        let file_uri = format!("file://{}", file_abs.display());

        let result = run_lsp_completion(
            &mut client,
            &root_abs,
            &root_uri,
            &file_uri,
            &content,
            line,
            col,
        );

        match result {
            Ok(choices) => {
                client.close();
                self.set_ready(format!("{} completion items", choices.len()));
                Ok(choices)
            }
            Err(err) => {
                client.kill();
                self.set_error(FactState::Error, err.clone());
                Err(err)
            }
        }
    }

    /// Requests completion at an absolute 0-based byte offset into `file`.
    ///
    /// The source byte offset matches `Span` offsets used by the document
    /// model. It is clamped to a valid UTF-8 char boundary and line before
    /// conversion to an LSP UTF-16 position.
    pub fn completion_at_byte_offset(
        &mut self,
        file: &str,
        byte_offset: usize,
    ) -> Result<Vec<Choice>, String> {
        let file_path = self.root.join(file);
        let content = match std::fs::read_to_string(&file_path) {
            Ok(content) => content,
            Err(err) => {
                let detail = format!("read {}: {err}", file_path.display());
                self.set_error(FactState::Error, detail.clone());
                return Err(detail);
            }
        };
        let (line, col) = source_offset_to_line_byte_column(&content, byte_offset);
        self.completion(file, line, col)
    }

    /// Requests nixd diagnostics for `file`.
    ///
    /// Diagnostics contain 0-based byte ranges into the exact source read
    /// from `file`. A publishDiagnostics notification for the opened file URI
    /// must arrive within a bounded timeout. Missing nixd reports the
    /// unavailable state; unsupported, failed, or timed out diagnostics report
    /// the error state.
    pub fn diagnostics(&mut self, file: &str) -> Result<Vec<NixdDiagnostic>, String> {
        self.begin_loading();
        let file_path = self.root.join(file);
        let content = match std::fs::read_to_string(&file_path) {
            Ok(content) => content,
            Err(err) => {
                let detail = format!("read {}: {err}", file_path.display());
                self.set_error(FactState::Error, detail.clone());
                return Err(detail);
            }
        };

        let mut client = match self.spawn_client() {
            Ok(client) => client,
            Err(err) => return Err(err),
        };

        let root_abs = self
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.root.clone());
        let root_uri = format!("file://{}", root_abs.display());
        let file_abs = file_path
            .canonicalize()
            .unwrap_or_else(|_| root_abs.join(file));
        let file_uri = format!("file://{}", file_abs.display());

        let result = run_lsp_diagnostics(&mut client, &root_abs, &root_uri, &file_uri, &content);

        match result {
            Ok(diagnostics) => {
                client.close();
                self.set_ready(format!("{} diagnostics", diagnostics.len()));
                Ok(diagnostics)
            }
            Err(err) => {
                client.kill();
                self.set_error(FactState::Error, err.clone());
                Err(err)
            }
        }
    }

    /// Requests hover text at a source position.
    ///
    /// The `line` and `col` semantics match [`NixdService::completion`]:
    /// `line` is 1-based and `col` is a 0-based byte offset within that line.
    /// A null hover response returns `Ok(None)`.
    pub fn hover(&mut self, file: &str, line: u32, col: u32) -> Result<Option<String>, String> {
        self.begin_loading();
        let file_path = self.root.join(file);
        let content = match std::fs::read_to_string(&file_path) {
            Ok(content) => content,
            Err(err) => {
                let detail = format!("read {}: {err}", file_path.display());
                self.set_error(FactState::Error, detail.clone());
                return Err(detail);
            }
        };

        let mut client = match self.spawn_client() {
            Ok(client) => client,
            Err(err) => return Err(err),
        };

        let root_abs = self
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.root.clone());
        let root_uri = format!("file://{}", root_abs.display());
        let file_abs = file_path
            .canonicalize()
            .unwrap_or_else(|_| root_abs.join(file));
        let file_uri = format!("file://{}", file_abs.display());

        let result = run_lsp_hover(
            &mut client,
            &root_abs,
            &root_uri,
            &file_uri,
            &content,
            line,
            col,
        );

        match result {
            Ok(Some(text)) => {
                client.close();
                self.set_ready(format!("hover text ({} bytes)", text.len()));
                Ok(Some(text))
            }
            Ok(None) => {
                client.close();
                self.set_ready("no hover information".to_string());
                Ok(None)
            }
            Err(err) => {
                client.kill();
                self.set_error(FactState::Error, err.clone());
                Err(err)
            }
        }
    }

    /// Requests hover text at an absolute 0-based byte offset into `file`.
    pub fn hover_at_byte_offset(
        &mut self,
        file: &str,
        byte_offset: usize,
    ) -> Result<Option<String>, String> {
        let file_path = self.root.join(file);
        let content = match std::fs::read_to_string(&file_path) {
            Ok(content) => content,
            Err(err) => {
                let detail = format!("read {}: {err}", file_path.display());
                self.set_error(FactState::Error, detail.clone());
                return Err(detail);
            }
        };
        let (line, col) = source_offset_to_line_byte_column(&content, byte_offset);
        self.hover(file, line, col)
    }

    pub fn shutdown(&mut self) {
        self.status = NixdStatus {
            status: FactStatus {
                state: FactState::Unavailable,
                detail: Some("nixd service shut down".to_string()),
                version_key: self.status.version.clone(),
            },
            version: self.status.version.clone(),
            detail: Some("nixd service shut down".to_string()),
        };
    }

    fn begin_loading(&mut self) {
        self.status = NixdStatus {
            status: FactStatus {
                state: FactState::Loading,
                detail: Some("starting nixd".to_string()),
                version_key: self.status.version.clone(),
            },
            version: self.status.version.clone(),
            detail: Some("starting nixd".to_string()),
        };
    }

    fn set_ready(&mut self, detail: String) {
        let version = self.status.version.clone();
        self.status = NixdStatus {
            status: FactStatus {
                state: FactState::Ready,
                detail: Some(detail.clone()),
                version_key: version.clone(),
            },
            version,
            detail: Some(detail),
        };
    }

    fn set_error(&mut self, state: FactState, detail: String) {
        self.status = NixdStatus {
            status: FactStatus {
                state,
                detail: Some(detail.clone()),
                version_key: self.status.version.clone(),
            },
            version: self.status.version.clone(),
            detail: Some(detail),
        };
    }

    fn spawn_client(&mut self) -> Result<LspClient, String> {
        match spawn_lsp_client(&self.root) {
            Ok(client) => Ok(client),
            Err((state, detail)) => {
                self.set_error(state, detail.clone());
                Err(detail)
            }
        }
    }
}

fn spawn_lsp_client(root: &Path) -> Result<LspClient, (FactState, String)> {
    let mut child = match Command::new("nixd")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err((FactState::Unavailable, format!("nixd not found: {err}")));
        }
        Err(err) => {
            return Err((FactState::Error, format!("failed to spawn nixd: {err}")));
        }
    };

    let stdin = match child.stdin.take() {
        Some(stdin) => stdin,
        None => {
            kill_child(&mut child);
            return Err((FactState::Error, "nixd stdin unavailable".to_string()));
        }
    };
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            kill_child(&mut child);
            return Err((FactState::Error, "nixd stdout unavailable".to_string()));
        }
    };
    let stderr = match child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            kill_child(&mut child);
            return Err((FactState::Error, "nixd stderr unavailable".to_string()));
        }
    };

    let (tx, rx) = mpsc::channel();
    let reader = thread::spawn(move || read_lsp_messages(stdout, tx));
    let stderr_buffer = Arc::new(Mutex::new(String::new()));
    let stderr_clone = stderr_buffer.clone();
    let stderr_thread = thread::spawn(move || drain_stderr(stderr, stderr_clone));

    Ok(LspClient {
        child,
        stdin,
        rx,
        next_id: 1,
        reader: Some(reader),
        stderr_thread: Some(stderr_thread),
        stderr_buffer,
    })
}

fn kill_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn initialize_session(
    client: &mut LspClient,
    root_abs: &Path,
    root_uri: &str,
    file_uri: &str,
    content: &str,
) -> Result<(), String> {
    let initialize_params = json!({
        "processId": Value::Null,
        "rootPath": root_abs.display().to_string(),
        "rootUri": root_uri,
        "capabilities": {
            "textDocument": {
                "completion": {
                    "completionItem": {
                        "snippetSupport": false
                    }
                },
                "hover": {
                    "contentFormat": ["markdown", "plaintext"]
                },
                "publishDiagnostics": {}
            },
            "workspace": {
                "configuration": true,
                "workspaceFolders": true
            }
        },
        "workspaceFolders": [
            { "uri": root_uri, "name": "workspace" }
        ]
    });
    client.request("initialize", initialize_params, INITIALIZE_TIMEOUT)?;
    client.notify("initialized", json!({}))?;
    client.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": file_uri,
                "languageId": "nix",
                "version": 1,
                "text": content
            }
        }),
    )?;
    Ok(())
}

fn run_lsp_completion(
    client: &mut LspClient,
    root_abs: &Path,
    root_uri: &str,
    file_uri: &str,
    content: &str,
    line: u32,
    col: u32,
) -> Result<Vec<Choice>, String> {
    initialize_session(client, root_abs, root_uri, file_uri, content)?;
    let (lsp_line, lsp_character) = source_position_to_lsp_position(content, line, col);
    let result = client.request(
        "textDocument/completion",
        json!({
            "textDocument": { "uri": file_uri },
            "position": { "line": lsp_line, "character": lsp_character }
        }),
        COMPLETION_TIMEOUT,
    )?;
    Ok(parse_completion_items(&result))
}

fn run_lsp_diagnostics(
    client: &mut LspClient,
    root_abs: &Path,
    root_uri: &str,
    file_uri: &str,
    content: &str,
) -> Result<Vec<NixdDiagnostic>, String> {
    initialize_session(client, root_abs, root_uri, file_uri, content)?;
    let params = client.wait_for_publish_diagnostics(file_uri, DIAGNOSTICS_TIMEOUT)?;
    parse_publish_diagnostics(&params, content)
}

fn run_lsp_hover(
    client: &mut LspClient,
    root_abs: &Path,
    root_uri: &str,
    file_uri: &str,
    content: &str,
    line: u32,
    col: u32,
) -> Result<Option<String>, String> {
    initialize_session(client, root_abs, root_uri, file_uri, content)?;
    let (lsp_line, lsp_character) = source_position_to_lsp_position(content, line, col);
    let result = client.request(
        "textDocument/hover",
        json!({
            "textDocument": { "uri": file_uri },
            "position": { "line": lsp_line, "character": lsp_character }
        }),
        HOVER_TIMEOUT,
    )?;
    Ok(extract_hover_text(&result))
}

fn parse_completion_items(result: &Value) -> Vec<Choice> {
    let items: &[Value] = match result {
        Value::Array(items) => items,
        Value::Object(map) => map
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]),
        _ => &[],
    };
    let mut choices: Vec<Choice> = Vec::new();
    for item in items {
        let Some(label) = item.get("label").and_then(Value::as_str) else {
            continue;
        };
        let detail = item
            .get("detail")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let value = item
            .get("insertText")
            .and_then(Value::as_str)
            .or_else(|| {
                item.get("textEdit")
                    .and_then(|edit| edit.get("newText"))
                    .and_then(Value::as_str)
            })
            .unwrap_or(label);
        if choices
            .iter()
            .any(|choice| choice.label == label && choice.value == value)
        {
            continue;
        }
        choices.push(Choice {
            label: label.to_string(),
            value: value.to_string(),
            source: Some("nixd".to_string()),
            version: None,
            state: None,
            detail,
            deprecated: false,
        });
    }
    choices
}

fn parse_publish_diagnostics(params: &Value, source: &str) -> Result<Vec<NixdDiagnostic>, String> {
    let items = params
        .get("diagnostics")
        .and_then(Value::as_array)
        .ok_or_else(|| "publishDiagnostics missing diagnostics array".to_string())?;
    let mut diagnostics = Vec::with_capacity(items.len());
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        let range = object.get("range");
        let start = range
            .and_then(|range| range.get("start"))
            .map(|position| {
                lsp_position_to_source_offset(
                    source,
                    json_u32(position, "line"),
                    json_u32(position, "character"),
                )
            })
            .unwrap_or(0);
        let end = range
            .and_then(|range| range.get("end"))
            .map(|position| {
                lsp_position_to_source_offset(
                    source,
                    json_u32(position, "line"),
                    json_u32(position, "character"),
                )
            })
            .unwrap_or(start);
        let end = end.max(start);
        let severity = severity_label(object.get("severity"));
        let message = object
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let source = object
            .get("source")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        diagnostics.push(NixdDiagnostic {
            start,
            end,
            severity,
            message,
            source,
        });
    }
    Ok(diagnostics)
}

fn json_u32(value: &Value, field: &str) -> u32 {
    value
        .get(field)
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(u32::MAX as u64) as u32
}

fn severity_label(value: Option<&Value>) -> String {
    match value {
        Some(Value::Number(number)) => match number.as_u64() {
            Some(1) => "error".to_string(),
            Some(2) => "warning".to_string(),
            Some(3) => "information".to_string(),
            Some(4) => "hint".to_string(),
            _ => "error".to_string(),
        },
        Some(Value::String(severity)) if !severity.is_empty() => severity.to_lowercase(),
        _ => "error".to_string(),
    }
}

fn extract_hover_text(result: &Value) -> Option<String> {
    if result.is_null() {
        return None;
    }
    let contents = result.get("contents").unwrap_or(result);
    let text = hover_contents_text(contents)?;
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn hover_contents_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.to_string()),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .filter_map(hover_contents_text)
                .filter(|part| !part.is_empty())
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("\n"))
            }
        }
        Value::Object(map) => {
            if let Some(text) = map.get("value").and_then(Value::as_str) {
                return Some(text.to_string());
            }
            map.get("contents").and_then(hover_contents_text)
        }
        _ => None,
    }
}

fn clamped_line_index(source: &str, line0: usize) -> usize {
    let last_line = source.bytes().filter(|byte| *byte == b'\n').count();
    line0.min(last_line)
}

fn line_content_bounds(source: &str, line0: usize) -> (usize, usize) {
    let line0 = clamped_line_index(source, line0);
    let start = if line0 == 0 {
        0
    } else {
        source
            .match_indices('\n')
            .nth(line0 - 1)
            .map(|(index, _)| index + 1)
            .unwrap_or(source.len())
    };
    let raw_end = source[start..]
        .find('\n')
        .map(|index| start + index)
        .unwrap_or(source.len());
    let end = if raw_end > start && source.as_bytes()[raw_end - 1] == b'\r' {
        raw_end - 1
    } else {
        raw_end
    };
    (start, end)
}

/// Converts a 1-based line and 0-based byte offset within that line into an
/// LSP 0-based line and UTF-16 code-unit character offset. The line and column
/// are clamped to the source and to a UTF-8 char boundary so conversion never
/// panics or splits a character.
fn source_position_to_lsp_position(source: &str, line: u32, col: u32) -> (u32, u32) {
    let line0 = clamped_line_index(source, line.saturating_sub(1) as usize);
    let (start, end) = line_content_bounds(source, line0);
    let max_col = end.saturating_sub(start);
    let requested = (col as usize).min(max_col);
    let mut offset = start + requested;
    while offset > start && !source.is_char_boundary(offset) {
        offset -= 1;
    }
    let utf16: usize = source[start..offset].chars().map(char::len_utf16).sum();
    (
        u32::try_from(line0).unwrap_or(u32::MAX),
        u32::try_from(utf16).unwrap_or(u32::MAX),
    )
}

/// Converts an LSP 0-based line and UTF-16 code-unit character offset into an
/// absolute 0-based byte offset into the source. Positions are clamped to the
/// line content and to a UTF-8 char boundary.
fn lsp_position_to_source_offset(source: &str, line0: u32, character: u32) -> usize {
    let line0 = clamped_line_index(source, line0 as usize);
    let (start, end) = line_content_bounds(source, line0);
    let target = character as usize;
    let mut units = 0usize;
    let mut offset = start;
    for ch in source[start..end].chars() {
        let width = ch.len_utf16();
        if units.saturating_add(width) > target {
            break;
        }
        units += width;
        offset += ch.len_utf8();
    }
    offset
}

/// Converts an absolute 0-based byte offset into a 1-based line and 0-based
/// byte offset within that line, clamped to a valid UTF-8 char boundary.
fn source_offset_to_line_byte_column(source: &str, byte_offset: usize) -> (u32, u32) {
    let mut offset = byte_offset.min(source.len());
    while offset > 0 && !source.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &source[..offset];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1;
    let line_start = before.rfind('\n').map(|index| index + 1).unwrap_or(0);
    let col = offset.saturating_sub(line_start) as u32;
    (line, col)
}

struct LspClient {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Result<Value, String>>,
    next_id: i64,
    reader: Option<JoinHandle<()>>,
    stderr_thread: Option<JoinHandle<()>>,
    stderr_buffer: Arc<Mutex<String>>,
}

impl LspClient {
    fn send_value(&mut self, value: &Value) -> Result<(), String> {
        let body = serde_json::to_string(value).map_err(|err| format!("serialize LSP: {err}"))?;
        let header = format!("Content-Length: {}\r\n\r\n", body.len());
        self.stdin
            .write_all(header.as_bytes())
            .map_err(|err| format!("write nixd header: {err}"))?;
        self.stdin
            .write_all(body.as_bytes())
            .map_err(|err| format!("write nixd body: {err}"))?;
        self.stdin
            .flush()
            .map_err(|err| format!("flush nixd stdin: {err}"))
    }

    fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.send_value(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        }))?;
        self.wait_response(id, timeout)
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.send_value(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }))
    }

    fn answer_server_request(&mut self, message: &Value) -> Result<(), String> {
        let Some(request_id) = message.get("id").cloned() else {
            return Ok(());
        };
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let result = if method == "workspace/configuration" {
            let count = message
                .get("params")
                .and_then(|params| params.get("items"))
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            Value::Array(vec![Value::Null; count])
        } else {
            Value::Null
        };
        self.send_value(&json!({
            "jsonrpc": "2.0",
            "id": request_id,
            "result": result
        }))
    }

    fn wait_response(&mut self, id: i64, timeout: Duration) -> Result<Value, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(format!("timed out waiting for nixd response {id}"));
            }
            let remaining = deadline.saturating_duration_since(now);
            let message = match self.rx.recv_timeout(remaining) {
                Ok(Ok(message)) => message,
                Ok(Err(err)) => return Err(err),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    return Err(format!("timed out waiting for nixd response {id}"));
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("nixd connection closed".to_string());
                }
            };
            let message_id = message.get("id").cloned();
            let has_method = message.get("method").is_some();
            if message_id == Some(json!(id)) && !has_method {
                if let Some(error) = message.get("error") {
                    return Err(format!("nixd error: {error}"));
                }
                return Ok(message.get("result").cloned().unwrap_or(Value::Null));
            }
            if has_method {
                self.answer_server_request(&message)?;
            }
        }
    }

    fn wait_for_publish_diagnostics(
        &mut self,
        file_uri: &str,
        timeout: Duration,
    ) -> Result<Value, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err("timed out waiting for nixd diagnostics".to_string());
            }
            let remaining = deadline.saturating_duration_since(now);
            let message = match self.rx.recv_timeout(remaining) {
                Ok(Ok(message)) => message,
                Ok(Err(err)) => return Err(err),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    return Err("timed out waiting for nixd diagnostics".to_string());
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("nixd connection closed".to_string());
                }
            };
            let method = message.get("method").and_then(Value::as_str);
            if method == Some("textDocument/publishDiagnostics") {
                let params = message.get("params").cloned().unwrap_or(Value::Null);
                if params.get("uri").and_then(Value::as_str) == Some(file_uri) {
                    return Ok(params);
                }
                continue;
            }
            if method.is_some() && message.get("id").is_some() {
                self.answer_server_request(&message)?;
            }
        }
    }

    fn close(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        let _ = self.send_value(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "shutdown",
            "params": Value::Null
        }));
        let _ = self.notify("exit", Value::Null);
        let _ = self.stdin.flush();
        self.wait_or_kill(SHUTDOWN_TIMEOUT);
        self.finish_threads();
    }

    fn kill(&mut self) {
        kill_child(&mut self.child);
        self.finish_threads();
    }

    fn wait_or_kill(&mut self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        kill_child(&mut self.child);
                        return;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => {
                    kill_child(&mut self.child);
                    return;
                }
            }
        }
    }

    fn finish_threads(&mut self) {
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.stderr_thread.take() {
            let _ = handle.join();
        }
        let _ = self.stderr_buffer.lock().map(|buffer| buffer.len());
    }
}

fn read_lsp_messages(stdout: impl Read, tx: mpsc::Sender<Result<Value, String>>) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut content_length: Option<usize> = None;
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    let _ = tx.send(Err("nixd closed stdout".to_string()));
                    return;
                }
                Ok(_) => {}
                Err(err) => {
                    let _ = tx.send(Err(format!("read nixd stdout: {err}")));
                    return;
                }
            }
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some((name, value)) = trimmed.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    content_length = value.trim().parse::<usize>().ok();
                }
            }
        }
        let Some(length) = content_length else {
            let _ = tx.send(Err("nixd message missing Content-Length".to_string()));
            return;
        };
        let mut body = vec![0u8; length];
        if let Err(err) = reader.read_exact(&mut body) {
            let _ = tx.send(Err(format!("read nixd message body: {err}")));
            return;
        }
        match serde_json::from_slice::<Value>(&body) {
            Ok(value) => {
                if tx.send(Ok(value)).is_err() {
                    return;
                }
            }
            Err(err) => {
                let _ = tx.send(Err(format!("parse nixd JSON-RPC message: {err}")));
                return;
            }
        }
    }
}

fn drain_stderr(stderr: impl Read, buffer: Arc<Mutex<String>>) {
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                if let Ok(mut buffer) = buffer.lock() {
                    if buffer.len() < 8192 {
                        buffer.push_str(&line);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn source_position_converts_to_lsp_utf16_position() {
        let ascii = "abc\ndef\n";
        assert_eq!(source_position_to_lsp_position(ascii, 1, 0), (0, 0));
        assert_eq!(source_position_to_lsp_position(ascii, 1, 2), (0, 2));
        assert_eq!(source_position_to_lsp_position(ascii, 2, 3), (1, 3));
        assert_eq!(source_position_to_lsp_position(ascii, 0, 99), (0, 3));
        assert_eq!(source_position_to_lsp_position(ascii, 99, 2), (2, 0));

        let unicode = "aé😀b\n  λx\n";
        assert_eq!(source_position_to_lsp_position(unicode, 1, 0), (0, 0));
        assert_eq!(source_position_to_lsp_position(unicode, 1, 1), (0, 1));
        assert_eq!(source_position_to_lsp_position(unicode, 1, 3), (0, 2));
        assert_eq!(source_position_to_lsp_position(unicode, 1, 7), (0, 4));
        assert_eq!(source_position_to_lsp_position(unicode, 1, 8), (0, 5));
        assert_eq!(source_position_to_lsp_position(unicode, 1, 999), (0, 5));
        // Byte column inside a multibyte char is clamped back to its boundary.
        assert_eq!(source_position_to_lsp_position(unicode, 1, 2), (0, 1));
        assert_eq!(source_position_to_lsp_position(unicode, 2, 2), (1, 2));
        assert_eq!(source_position_to_lsp_position(unicode, 2, 4), (1, 3));
        assert_eq!(source_position_to_lsp_position(unicode, 2, 999), (1, 4));
    }

    #[test]
    fn lsp_position_converts_to_source_byte_offset() {
        let ascii = "abc\r\ndef";
        assert_eq!(lsp_position_to_source_offset(ascii, 0, 0), 0);
        assert_eq!(lsp_position_to_source_offset(ascii, 0, 3), 3);
        assert_eq!(lsp_position_to_source_offset(ascii, 0, 99), 3);
        assert_eq!(lsp_position_to_source_offset(ascii, 1, 2), 7);
        assert_eq!(lsp_position_to_source_offset(ascii, 99, 99), 8);

        let unicode = "aé😀b\n  λx\n";
        assert_eq!(lsp_position_to_source_offset(unicode, 0, 0), 0);
        assert_eq!(lsp_position_to_source_offset(unicode, 0, 1), 1);
        assert_eq!(lsp_position_to_source_offset(unicode, 0, 2), 3);
        assert_eq!(lsp_position_to_source_offset(unicode, 0, 4), 7);
        assert_eq!(lsp_position_to_source_offset(unicode, 0, 5), 8);
        assert_eq!(lsp_position_to_source_offset(unicode, 0, 99), 8);
        // UTF-16 offset inside a surrogate pair clamps to the char boundary.
        assert_eq!(lsp_position_to_source_offset(unicode, 0, 3), 3);
        assert_eq!(lsp_position_to_source_offset(unicode, 1, 2), 11);
        assert_eq!(lsp_position_to_source_offset(unicode, 1, 3), 13);
        assert_eq!(lsp_position_to_source_offset(unicode, 1, 99), 14);

        let (line, col) = source_offset_to_line_byte_column(unicode, 11);
        assert_eq!((line, col), (2, 2));
        let (line, col) = source_offset_to_line_byte_column(unicode, 999);
        assert_eq!((line, col), (3, 0));
        // Clamp to a char boundary when given an offset inside a multibyte char.
        let (line, col) = source_offset_to_line_byte_column(unicode, 2);
        assert_eq!((line, col), (1, 1));
    }

    #[test]
    fn parse_publish_diagnostics_maps_ranges_and_severities() {
        let source = "let\n  x = \"é😀\";\n  y = bad;\nin x\n";
        let params = json!({
            "uri": "file:///repo/flake.nix",
            "diagnostics": [
                {
                    "range": {
                        "start": { "line": 1, "character": 6 },
                        "end": { "line": 1, "character": 12 }
                    },
                    "severity": 1,
                    "message": "undefined variable",
                    "source": "nixd"
                },
                {
                    "range": {
                        "start": { "line": 2, "character": 2 },
                        "end": { "line": 2, "character": 999999 }
                    },
                    "severity": 2,
                    "message": "unused binding"
                },
                {
                    "range": {
                        "start": { "line": 0, "character": 0 },
                        "end": { "line": 0, "character": 3 }
                    },
                    "severity": 3,
                    "message": "info message",
                    "source": "nixd"
                },
                {
                    "range": {
                        "start": { "line": 99, "character": 0 },
                        "end": { "line": 99, "character": 5 }
                    },
                    "severity": 4,
                    "message": "hint message"
                }
            ]
        });
        let parsed = parse_publish_diagnostics(&params, source).unwrap();
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].start, 10);
        assert_eq!(parsed[0].end, 19);
        assert_eq!(parsed[0].severity, "error");
        assert_eq!(parsed[0].message, "undefined variable");
        assert_eq!(parsed[0].source.as_deref(), Some("nixd"));
        assert_eq!(parsed[1].start, 22);
        assert_eq!(parsed[1].end, 30);
        assert_eq!(parsed[1].severity, "warning");
        assert_eq!(parsed[1].source, None);
        assert_eq!(parsed[2].start, 0);
        assert_eq!(parsed[2].end, 3);
        assert_eq!(parsed[2].severity, "information");
        assert_eq!(parsed[3].start, source.len());
        assert_eq!(parsed[3].end, source.len());
        assert_eq!(parsed[3].severity, "hint");

        assert!(parse_publish_diagnostics(&json!({ "uri": "file:///x" }), source).is_err());
    }

    #[test]
    fn hover_extracts_supported_content_shapes() {
        assert_eq!(
            extract_hover_text(&json!({
                "contents": { "kind": "markdown", "value": "## package\n`hello`" }
            })),
            Some("## package\n`hello`".to_string())
        );
        assert_eq!(
            extract_hover_text(&json!({ "contents": "plain string" })),
            Some("plain string".to_string())
        );
        assert_eq!(
            extract_hover_text(&json!({
                "contents": { "language": "nix", "value": "x: x" }
            })),
            Some("x: x".to_string())
        );
        assert_eq!(
            extract_hover_text(&json!({
                "contents": [
                    "first",
                    { "language": "nix", "value": "second" }
                ]
            })),
            Some("first\nsecond".to_string())
        );
        assert_eq!(extract_hover_text(&Value::Null), None);
        assert_eq!(extract_hover_text(&json!({ "contents": null })), None);
        assert_eq!(extract_hover_text(&json!({ "contents": [] })), None);
    }

    #[test]
    fn lsp_json_framing_reads_multiple_messages() {
        let first = r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#;
        let second = r#"{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":"file:///x.nix","diagnostics":[]}}"#;
        let framed = format!(
            "Content-Length: {}\r\n\r\n{}content-length: {}\r\n\r\n{}",
            first.len(),
            first,
            second.len(),
            second
        );
        let (tx, rx) = mpsc::channel();
        read_lsp_messages(Cursor::new(framed.into_bytes()), tx);
        let first = rx.recv().unwrap().unwrap();
        assert_eq!(first["id"], json!(1));
        let second = rx.recv().unwrap().unwrap();
        assert_eq!(second["method"], json!("textDocument/publishDiagnostics"));
        assert_eq!(second["params"]["uri"], json!("file:///x.nix"));
        assert!(rx.recv().unwrap().is_err());
    }
}
