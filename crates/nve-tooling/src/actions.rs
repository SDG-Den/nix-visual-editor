use crate::schema::SchemaRuntime;
use crate::util::{
    atomic_write, copy_repo_tree, line_diff, sha256_hex, truncate_utf8, unique_temp_dir,
    MAX_CAPTURE_BYTES,
};
use nve_model::{
    ActionResult, ActionSpec, DerivedValue, EffectDomain, FactMeta, FactState, ProvenanceSource,
};
use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const ACTION_TIMEOUT_MS: u64 = 120_000;

#[derive(Debug, Clone, Default)]
pub struct ProcessOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

pub trait ProcessRunner: Send + Sync {
    fn run(
        &self,
        program: &str,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
        timeout_ms: Option<u64>,
    ) -> Result<ProcessOutput, String>;
}

#[derive(Debug, Clone, Default)]
pub struct RealRunner;

impl ProcessRunner for RealRunner {
    fn run(
        &self,
        program: &str,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
        timeout_ms: Option<u64>,
    ) -> Result<ProcessOutput, String> {
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.env_clear();
        for key in ALLOWED_ENV {
            if let Ok(value) = std::env::var(key) {
                command.env(key, value);
            }
        }
        for (key, value) in std::env::vars() {
            if key.starts_with("NIX_") || is_proxy_env(&key) {
                command.env(key, value);
            }
        }
        for (key, value) in env {
            command.env(key, value);
        }

        let mut child = command
            .spawn()
            .map_err(|err| format!("spawn {program}: {err}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| format!("{program} stdout unavailable"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| format!("{program} stderr unavailable"))?;
        let stdout_handle = thread::spawn(move || read_bounded(stdout));
        let stderr_handle = thread::spawn(move || read_bounded(stderr));

        let start = Instant::now();
        let mut timed_out = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {
                    if let Some(timeout_ms) = timeout_ms {
                        if start.elapsed() >= Duration::from_millis(timeout_ms) {
                            timed_out = true;
                            let _ = child.kill();
                            break child.wait().ok();
                        }
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("wait {program}: {err}"));
                }
            }
        };

        let stdout_bytes = stdout_handle.join().unwrap_or_default();
        let stderr_bytes = stderr_handle.join().unwrap_or_default();
        Ok(ProcessOutput {
            exit_code: status.and_then(|status| status.code()),
            stdout: String::from_utf8_lossy(&stdout_bytes).to_string(),
            stderr: String::from_utf8_lossy(&stderr_bytes).to_string(),
            timed_out,
        })
    }
}

const ALLOWED_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
    "TMP",
    "TEMP",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TERM",
    "TZ",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_RUNTIME_DIR",
    "XDG_STATE_HOME",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "LOCALE_ARCHIVE",
    "NIX_PATH",
    "NIX_CONF_DIR",
    "NIX_USER_CONF_FILES",
    "NIX_REMOTE",
    "NIX_STORE_DIR",
    "NIX_STATE_DIR",
    "NIX_DATA_DIR",
    "NIX_CONFIG",
];

fn is_proxy_env(key: &str) -> bool {
    matches!(
        key,
        "http_proxy" | "https_proxy" | "HTTP_PROXY" | "HTTPS_PROXY" | "NO_PROXY" | "no_proxy"
    )
}

fn read_bounded(mut reader: impl Read) -> Vec<u8> {
    let mut output = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                if output.len() < MAX_CAPTURE_BYTES {
                    let remaining = MAX_CAPTURE_BYTES - output.len();
                    let take = count.min(remaining);
                    output.extend_from_slice(&buffer[..take]);
                }
            }
        }
    }
    output
}

#[derive(Debug, Clone)]
struct PendingLockUpdate {
    preimage_hash: String,
    new_lock: Vec<u8>,
    diff: String,
}

pub struct ActionRunner {
    pub root: PathBuf,
    runner: Arc<dyn ProcessRunner>,
    pending: Mutex<HashMap<String, PendingLockUpdate>>,
}

impl fmt::Debug for ActionRunner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionRunner")
            .field("root", &self.root)
            .finish()
    }
}

impl Default for ActionRunner {
    fn default() -> Self {
        Self::new(PathBuf::new())
    }
}

impl Clone for ActionRunner {
    fn clone(&self) -> Self {
        let pending = self
            .pending
            .lock()
            .map(|map| map.clone())
            .unwrap_or_default();
        Self {
            root: self.root.clone(),
            runner: self.runner.clone(),
            pending: Mutex::new(pending),
        }
    }
}

impl ActionRunner {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::with_runner(root, Arc::new(RealRunner))
    }

    pub fn with_runner(root: impl Into<PathBuf>, runner: Arc<dyn ProcessRunner>) -> Self {
        Self {
            root: root.into(),
            runner,
            pending: Mutex::new(HashMap::new()),
        }
    }

    pub fn specs(&self) -> Vec<ActionSpec> {
        let version = SchemaRuntime::load_builtin().version().to_string();
        let schema_source = Some("part1".to_string());
        let schema_version = Some(version);
        vec![
            ActionSpec {
                id: "lock_update_preview".to_string(),
                label: "Preview lock update".to_string(),
                tool: "nix flake update".to_string(),
                targets: vec!["flake.lock".to_string()],
                effect_domains: vec![
                    EffectDomain::new("network", &["read"]),
                    EffectDomain::new("lock_file", &["read"]),
                    EffectDomain::new("nix_store", &["write"]),
                ],
                mutating: false,
                confirmation: "none".to_string(),
                evaluation_policy: Some("impure".to_string()),
                output_policy: "capture_derived".to_string(),
                preview: Some("diff".to_string()),
                args: Vec::new(),
                description: Some(
                    "Run nix flake update in an isolated temporary copy and show the lock diff."
                        .to_string(),
                ),
                schema_source: schema_source.clone(),
                schema_version: schema_version.clone(),
            },
            ActionSpec {
                id: "lock_update_apply".to_string(),
                label: "Apply lock update".to_string(),
                tool: "nix flake update".to_string(),
                targets: vec!["flake.lock".to_string()],
                effect_domains: vec![
                    EffectDomain::new("lock_file", &["write"]),
                    EffectDomain::new("network", &["read"]),
                    EffectDomain::new("nix_store", &["write"]),
                ],
                mutating: true,
                confirmation: "explicit".to_string(),
                evaluation_policy: Some("impure".to_string()),
                output_policy: "capture_derived".to_string(),
                preview: Some("pending_preview".to_string()),
                args: Vec::new(),
                description: Some(
                    "Write the previewed flake.lock atomically after confirming the preimage."
                        .to_string(),
                ),
                schema_source: schema_source.clone(),
                schema_version: schema_version.clone(),
            },
            ActionSpec {
                id: "nix_flake_check".to_string(),
                label: "Run flake check".to_string(),
                tool: "nix flake check".to_string(),
                targets: vec!["flake.nix".to_string()],
                effect_domains: vec![
                    EffectDomain::new("nix_store", &["write"]),
                    EffectDomain::new("build_outputs", &["write"]),
                    EffectDomain::new("network", &["read"]),
                ],
                mutating: false,
                confirmation: "none".to_string(),
                evaluation_policy: Some("impure".to_string()),
                output_policy: "capture_bounded".to_string(),
                preview: None,
                args: Vec::new(),
                description: Some("Run nix flake check in the repository root.".to_string()),
                schema_source: schema_source.clone(),
                schema_version: schema_version.clone(),
            },
            ActionSpec {
                id: "build_package".to_string(),
                label: "Build default package".to_string(),
                tool: "nix build".to_string(),
                targets: vec!["flake.nix".to_string()],
                effect_domains: vec![
                    EffectDomain::new("nix_store", &["write"]),
                    EffectDomain::new("build_outputs", &["write"]),
                ],
                mutating: false,
                confirmation: "none".to_string(),
                evaluation_policy: Some("impure".to_string()),
                output_policy: "capture_bounded".to_string(),
                preview: None,
                args: vec![
                    ".#packages.x86_64-linux.default".to_string(),
                    "--no-link".to_string(),
                ],
                description: Some(
                    "Build the default x86_64-linux package without creating a result link."
                        .to_string(),
                ),
                schema_source: schema_source.clone(),
                schema_version: schema_version.clone(),
            },
            ActionSpec {
                id: "flake_outputs".to_string(),
                label: "Show flake outputs".to_string(),
                tool: "nix flake show".to_string(),
                targets: vec!["flake.nix".to_string()],
                effect_domains: vec![
                    EffectDomain::new("nix_store", &["write"]),
                    EffectDomain::new("network", &["read"]),
                ],
                mutating: false,
                confirmation: "none".to_string(),
                evaluation_policy: Some("impure".to_string()),
                output_policy: "capture_derived".to_string(),
                preview: None,
                args: vec!["--json".to_string()],
                description: Some("Capture nix flake show --json as a derived value.".to_string()),
                schema_source,
                schema_version,
            },
        ]
    }

    pub fn run(&self, action_id: &str, confirmed: bool) -> Result<ActionResult, String> {
        let specs = self.specs();
        let Some(spec) = specs.iter().find(|spec| spec.id == action_id) else {
            return Err(format!("unknown action: {action_id}"));
        };
        if spec.mutating && !confirmed {
            return Ok(blocked_result(spec, "explicit confirmation required"));
        }
        match action_id {
            "lock_update_preview" => self.run_lock_update_preview(spec),
            "lock_update_apply" => self.run_lock_update_apply(spec),
            "nix_flake_check" => self.run_simple(spec, "nix", &["flake", "check"]),
            "build_package" => self.run_simple(
                spec,
                "nix",
                &["build", ".#packages.x86_64-linux.default", "--no-link"],
            ),
            "flake_outputs" => self.run_flake_outputs(spec),
            other => Err(format!("unknown action: {other}")),
        }
    }

    fn run_lock_update_preview(&self, spec: &ActionSpec) -> Result<ActionResult, String> {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove("lock_update_apply");
        }
        let temp = unique_temp_dir("nve-lock-preview");
        if let Err(err) = copy_repo_tree(&self.root, &temp) {
            let _ = std::fs::remove_dir_all(&temp);
            return Ok(error_result(
                spec,
                None,
                "",
                format!("copy repository: {err}"),
            ));
        }
        let preimage_bytes = std::fs::read(self.root.join("flake.lock")).unwrap_or_default();
        let preimage_hash = sha256_hex(&preimage_bytes);
        let old_lock = String::from_utf8_lossy(&preimage_bytes).to_string();

        let args = vec!["flake".to_string(), "update".to_string()];
        let output = self
            .runner
            .run("nix", &args, &temp, &[], Some(ACTION_TIMEOUT_MS));
        let output = match output {
            Ok(output) => output,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&temp);
                return Ok(error_result(spec, None, "", err));
            }
        };
        if output.timed_out || output.exit_code != Some(0) {
            let _ = std::fs::remove_dir_all(&temp);
            let stderr = if output.timed_out {
                format!("{}\n[lock update preview timed out]", output.stderr)
            } else {
                output.stderr.clone()
            };
            return Ok(error_result_with_output(
                spec,
                output.exit_code,
                &output.stdout,
                &stderr,
            ));
        }

        let new_lock = match std::fs::read(temp.join("flake.lock")) {
            Ok(bytes) => bytes,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&temp);
                return Ok(error_result(
                    spec,
                    output.exit_code,
                    &output.stdout,
                    format!("read updated flake.lock: {err}"),
                ));
            }
        };
        let _ = std::fs::remove_dir_all(&temp);
        let new_lock_text = String::from_utf8_lossy(&new_lock).to_string();
        let diff = line_diff(&old_lock, &new_lock_text, "flake.lock");
        if let Ok(mut pending) = self.pending.lock() {
            pending.insert(
                "lock_update_apply".to_string(),
                PendingLockUpdate {
                    preimage_hash,
                    new_lock,
                    diff: diff.clone(),
                },
            );
        }
        Ok(ActionResult {
            action_id: spec.id.clone(),
            state: "success".to_string(),
            allowed: true,
            exit_code: output.exit_code,
            stdout: truncate_utf8(&output.stdout, MAX_CAPTURE_BYTES),
            stderr: truncate_utf8(&output.stderr, MAX_CAPTURE_BYTES),
            preview: Some(diff.clone()),
            derived: vec![DerivedValue {
                id: "lock_update_preview".to_string(),
                label: "Lock update preview".to_string(),
                value: diff,
                meta: FactMeta {
                    source: ProvenanceSource::Derived,
                    state: FactState::Ready,
                    detail: Some("isolated preview; repository untouched".to_string()),
                    ..FactMeta::default()
                },
            }],
            blocked_reason: None,
            effect_domains: spec.effect_domains.clone(),
            confirmation: spec.confirmation.clone(),
        })
    }

    fn run_lock_update_apply(&self, spec: &ActionSpec) -> Result<ActionResult, String> {
        let pending = match self.pending.lock() {
            Ok(map) => map.get("lock_update_apply").cloned(),
            Err(_) => None,
        };
        let Some(pending) = pending else {
            return Ok(blocked_result(spec, "no lock update preview available"));
        };
        let current_bytes = std::fs::read(self.root.join("flake.lock")).unwrap_or_default();
        let current_hash = sha256_hex(&current_bytes);
        if current_hash != pending.preimage_hash {
            if let Ok(mut map) = self.pending.lock() {
                map.remove("lock_update_apply");
            }
            return Ok(blocked_result(
                spec,
                "stale preview: flake.lock changed since preview",
            ));
        }
        if let Err(err) = atomic_write(&self.root.join("flake.lock"), &pending.new_lock) {
            return Ok(error_result(
                spec,
                None,
                "",
                format!("write flake.lock: {err}"),
            ));
        }
        if let Ok(mut map) = self.pending.lock() {
            map.remove("lock_update_apply");
        }
        Ok(ActionResult {
            action_id: spec.id.clone(),
            state: "success".to_string(),
            allowed: true,
            exit_code: Some(0),
            stdout: "updated flake.lock".to_string(),
            stderr: String::new(),
            preview: Some(pending.diff.clone()),
            derived: vec![DerivedValue {
                id: "lock_update_apply".to_string(),
                label: "Lock update applied".to_string(),
                value: "flake.lock updated".to_string(),
                meta: FactMeta {
                    source: ProvenanceSource::Derived,
                    state: FactState::Ready,
                    detail: Some("flake.lock written atomically".to_string()),
                    ..FactMeta::default()
                },
            }],
            blocked_reason: None,
            effect_domains: spec.effect_domains.clone(),
            confirmation: spec.confirmation.clone(),
        })
    }

    fn run_simple(
        &self,
        spec: &ActionSpec,
        program: &str,
        args: &[&str],
    ) -> Result<ActionResult, String> {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let output = self
            .runner
            .run(program, &args, &self.root, &[], Some(ACTION_TIMEOUT_MS));
        match output {
            Err(err) => Ok(error_result(spec, None, "", err)),
            Ok(output) => {
                let mut stderr = output.stderr.clone();
                if output.timed_out {
                    if !stderr.is_empty() {
                        stderr.push('\n');
                    }
                    stderr.push_str("[action timed out]");
                }
                let success = !output.timed_out && output.exit_code == Some(0);
                Ok(ActionResult {
                    action_id: spec.id.clone(),
                    state: if success { "success" } else { "error" }.to_string(),
                    allowed: true,
                    exit_code: output.exit_code,
                    stdout: truncate_utf8(&output.stdout, MAX_CAPTURE_BYTES),
                    stderr: truncate_utf8(&stderr, MAX_CAPTURE_BYTES),
                    preview: None,
                    derived: Vec::new(),
                    blocked_reason: None,
                    effect_domains: spec.effect_domains.clone(),
                    confirmation: spec.confirmation.clone(),
                })
            }
        }
    }

    fn run_flake_outputs(&self, spec: &ActionSpec) -> Result<ActionResult, String> {
        let args = vec![
            "flake".to_string(),
            "show".to_string(),
            "--json".to_string(),
        ];
        let output = self
            .runner
            .run("nix", &args, &self.root, &[], Some(ACTION_TIMEOUT_MS));
        match output {
            Err(err) => {
                let stderr = truncate_utf8(&err, MAX_CAPTURE_BYTES);
                Ok(ActionResult {
                    action_id: spec.id.clone(),
                    state: "error".to_string(),
                    allowed: true,
                    exit_code: None,
                    stdout: String::new(),
                    stderr,
                    preview: None,
                    derived: vec![DerivedValue {
                        id: "flake_outputs".to_string(),
                        label: "Flake outputs".to_string(),
                        value: String::new(),
                        meta: FactMeta {
                            source: ProvenanceSource::Evaluation,
                            state: FactState::Error,
                            detail: Some("nix flake show --json failed".to_string()),
                            ..FactMeta::default()
                        },
                    }],
                    blocked_reason: None,
                    effect_domains: spec.effect_domains.clone(),
                    confirmation: spec.confirmation.clone(),
                })
            }
            Ok(output) => {
                let mut stderr = output.stderr.clone();
                if output.timed_out {
                    if !stderr.is_empty() {
                        stderr.push('\n');
                    }
                    stderr.push_str("[action timed out]");
                }
                let success = !output.timed_out && output.exit_code == Some(0);
                let stdout = truncate_utf8(&output.stdout, MAX_CAPTURE_BYTES);
                Ok(ActionResult {
                    action_id: spec.id.clone(),
                    state: if success { "success" } else { "error" }.to_string(),
                    allowed: true,
                    exit_code: output.exit_code,
                    stdout: stdout.clone(),
                    stderr: truncate_utf8(&stderr, MAX_CAPTURE_BYTES),
                    preview: None,
                    derived: vec![DerivedValue {
                        id: "flake_outputs".to_string(),
                        label: "Flake outputs".to_string(),
                        value: stdout,
                        meta: FactMeta {
                            source: ProvenanceSource::Evaluation,
                            state: if success {
                                FactState::Ready
                            } else {
                                FactState::Error
                            },
                            detail: Some("nix flake show --json".to_string()),
                            ..FactMeta::default()
                        },
                    }],
                    blocked_reason: None,
                    effect_domains: spec.effect_domains.clone(),
                    confirmation: spec.confirmation.clone(),
                })
            }
        }
    }
}

fn blocked_result(spec: &ActionSpec, reason: &str) -> ActionResult {
    ActionResult {
        action_id: spec.id.clone(),
        state: "blocked".to_string(),
        allowed: false,
        exit_code: None,
        stdout: String::new(),
        stderr: String::new(),
        preview: None,
        derived: Vec::new(),
        blocked_reason: Some(reason.to_string()),
        effect_domains: spec.effect_domains.clone(),
        confirmation: spec.confirmation.clone(),
    }
}

fn error_result(
    spec: &ActionSpec,
    exit_code: Option<i32>,
    stdout: &str,
    stderr: String,
) -> ActionResult {
    error_result_with_output(spec, exit_code, stdout, &stderr)
}

fn error_result_with_output(
    spec: &ActionSpec,
    exit_code: Option<i32>,
    stdout: &str,
    stderr: &str,
) -> ActionResult {
    ActionResult {
        action_id: spec.id.clone(),
        state: "error".to_string(),
        allowed: true,
        exit_code,
        stdout: truncate_utf8(stdout, MAX_CAPTURE_BYTES),
        stderr: truncate_utf8(stderr, MAX_CAPTURE_BYTES),
        preview: None,
        derived: Vec::new(),
        blocked_reason: None,
        effect_domains: spec.effect_domains.clone(),
        confirmation: spec.confirmation.clone(),
    }
}
