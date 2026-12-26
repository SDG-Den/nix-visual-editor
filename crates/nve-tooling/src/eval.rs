use crate::actions::{ProcessRunner, RealRunner};
use crate::util::{truncate_utf8, MAX_CAPTURE_BYTES};
use nve_model::{ActionResult, DerivedValue, EffectDomain, FactMeta, FactState, ProvenanceSource};
use serde_json::json;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct EvaluationPolicy {
    pub pure: bool,
    pub allow_ifd: bool,
    pub allow_network: bool,
    pub store_mode: Option<String>,
    pub environment: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct EvaluationRequest {
    pub root: PathBuf,
    pub attr: Option<String>,
    pub system: Option<String>,
    pub arguments: Vec<String>,
    pub policy: EvaluationPolicy,
    pub timeout_ms: Option<u64>,
}

pub struct EvaluationService {
    runner: Arc<dyn ProcessRunner>,
}

impl fmt::Debug for EvaluationService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EvaluationService").finish()
    }
}

impl Default for EvaluationService {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for EvaluationService {
    fn clone(&self) -> Self {
        Self {
            runner: self.runner.clone(),
        }
    }
}

impl EvaluationService {
    pub fn new() -> Self {
        Self {
            runner: Arc::new(RealRunner),
        }
    }

    pub fn with_runner(runner: Arc<dyn ProcessRunner>) -> Self {
        Self { runner }
    }

    pub fn evaluate(&self, request: &EvaluationRequest) -> Result<ActionResult, String> {
        let effect_domains = vec![
            EffectDomain::new("evaluation", &["read"]),
            EffectDomain::new("nix_store", &["read", "write"]),
        ];
        let policy_value = serde_json::to_string(&json!({
            "pure": request.policy.pure,
            "allow_ifd": request.policy.allow_ifd,
            "allow_network": request.policy.allow_network,
            "store_mode": request.policy.store_mode,
        }))
        .unwrap_or_else(|_| "{}".to_string());
        let policy_derived = DerivedValue {
            id: "evaluation_policy".to_string(),
            label: "Evaluation policy".to_string(),
            value: policy_value,
            meta: FactMeta {
                source: ProvenanceSource::Evaluation,
                state: FactState::Ready,
                detail: Some("evaluation policy applied".to_string()),
                ..FactMeta::default()
            },
        };

        if request.policy.pure && (request.policy.allow_ifd || request.policy.allow_network) {
            return Ok(ActionResult {
                action_id: "evaluation".to_string(),
                state: "blocked".to_string(),
                allowed: false,
                exit_code: None,
                stdout: String::new(),
                stderr: String::new(),
                preview: None,
                derived: vec![policy_derived],
                blocked_reason: Some(
                    "pure evaluation cannot allow IFD or network access".to_string(),
                ),
                effect_domains,
                confirmation: "none".to_string(),
            });
        }

        let root = if request.root.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            request.root.clone()
        };
        let root_display = root.display().to_string();
        let mut args: Vec<String> = Vec::new();
        if let Some(attr) = &request.attr {
            args.push("eval".to_string());
            args.push("--json".to_string());
            push_policy_args(&mut args, &request.policy);
            if let Some(system) = &request.system {
                args.push("--system".to_string());
                args.push(system.clone());
            }
            args.extend(request.arguments.iter().cloned());
            args.push(format!("{root_display}#{attr}"));
        } else {
            args.push("flake".to_string());
            args.push("show".to_string());
            args.push("--json".to_string());
            push_policy_args(&mut args, &request.policy);
            if let Some(system) = &request.system {
                args.push("--system".to_string());
                args.push(system.clone());
            }
            args.extend(request.arguments.iter().cloned());
            args.push(root_display);
        }

        let timeout_ms = request.timeout_ms.unwrap_or(120_000);
        let env = request.policy.environment.clone();
        let output = self.runner.run("nix", &args, &root, &env, Some(timeout_ms));

        match output {
            Err(err) => Ok(ActionResult {
                action_id: "evaluation".to_string(),
                state: "error".to_string(),
                allowed: true,
                exit_code: None,
                stdout: String::new(),
                stderr: truncate_utf8(&err, MAX_CAPTURE_BYTES),
                preview: None,
                derived: vec![policy_derived],
                blocked_reason: None,
                effect_domains,
                confirmation: "none".to_string(),
            }),
            Ok(output) => {
                let stdout = truncate_utf8(&output.stdout, MAX_CAPTURE_BYTES);
                let mut stderr = truncate_utf8(&output.stderr, MAX_CAPTURE_BYTES);
                if output.timed_out {
                    if !stderr.is_empty() {
                        stderr.push('\n');
                    }
                    stderr.push_str("[evaluation timed out]");
                    stderr = truncate_utf8(&stderr, MAX_CAPTURE_BYTES);
                }
                let state = if output.timed_out {
                    "error"
                } else if output.exit_code == Some(0) {
                    "success"
                } else {
                    "error"
                };
                Ok(ActionResult {
                    action_id: "evaluation".to_string(),
                    state: state.to_string(),
                    allowed: true,
                    exit_code: output.exit_code,
                    stdout,
                    stderr,
                    preview: None,
                    derived: vec![policy_derived],
                    blocked_reason: None,
                    effect_domains,
                    confirmation: "none".to_string(),
                })
            }
        }
    }
}

fn push_policy_args(args: &mut Vec<String>, policy: &EvaluationPolicy) {
    if policy.pure {
        args.push("--option".to_string());
        args.push("pure-eval".to_string());
        args.push("true".to_string());
    }
    if policy.allow_ifd {
        args.push("--option".to_string());
        args.push("allow-import-from-derivation".to_string());
        args.push("true".to_string());
    }
    if policy.allow_network {
        args.push("--option".to_string());
        args.push("sandbox".to_string());
        args.push("false".to_string());
    }
}
