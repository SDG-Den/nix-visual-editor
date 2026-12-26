use nve_model::{Choice, DocumentModel, FactState, ModelNode};
use serde::{Deserialize, Serialize};

const BUILTIN_CATALOG: &str = include_str!("../../../catalogs/part1.json");

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub systems: Vec<String>,
    #[serde(default)]
    pub flake_ref_types: Vec<String>,
    #[serde(default)]
    pub flake_ref_examples: Vec<String>,
    #[serde(default)]
    pub lib_types: Vec<String>,
    #[serde(default)]
    pub builtins: Vec<String>,
    #[serde(default)]
    pub app_types: Vec<String>,
}

impl Catalog {
    fn fallback() -> Self {
        Self {
            version: "unavailable".to_string(),
            source: "fallback catalog".to_string(),
            systems: vec![
                "x86_64-linux".to_string(),
                "aarch64-linux".to_string(),
                "x86_64-darwin".to_string(),
                "aarch64-darwin".to_string(),
            ],
            flake_ref_types: vec![
                "github".to_string(),
                "git".to_string(),
                "path".to_string(),
                "tarball".to_string(),
                "indirect".to_string(),
            ],
            flake_ref_examples: vec![
                "github:NixOS/nixpkgs/nixos-unstable".to_string(),
                "path:./...".to_string(),
                "github:owner/repo/ref".to_string(),
            ],
            lib_types: vec![
                "bool".to_string(),
                "int".to_string(),
                "str".to_string(),
                "path".to_string(),
                "package".to_string(),
                "listOf".to_string(),
                "attrsOf".to_string(),
                "submodule".to_string(),
                "submoduleWith".to_string(),
                "enum".to_string(),
                "nullOr".to_string(),
                "anything".to_string(),
                "unspecified".to_string(),
            ],
            builtins: vec![
                "import".to_string(),
                "map".to_string(),
                "toString".to_string(),
                "throw".to_string(),
                "abort".to_string(),
                "derivation".to_string(),
            ],
            app_types: vec!["app".to_string()],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SchemaRuntime {
    pub catalog: Catalog,
    pub state: FactState,
    pub diagnostics: Vec<String>,
}

impl SchemaRuntime {
    pub fn load_builtin() -> Self {
        match serde_json::from_str::<Catalog>(BUILTIN_CATALOG) {
            Ok(catalog) if !catalog.version.is_empty() => Self {
                catalog,
                state: FactState::Ready,
                diagnostics: Vec::new(),
            },
            Ok(_) => Self {
                catalog: Catalog::fallback(),
                state: FactState::Error,
                diagnostics: vec!["builtin catalog has no version".to_string()],
            },
            Err(err) => Self {
                catalog: Catalog::fallback(),
                state: FactState::Error,
                diagnostics: vec![format!("builtin catalog parse error: {err}")],
            },
        }
    }

    pub fn version(&self) -> &str {
        &self.catalog.version
    }

    pub fn enrich(&self, model: &mut DocumentModel) {
        let version = self.catalog.version.clone();
        model.schema_version = Some(version.clone());
        let known_inputs = collect_known_inputs(model);

        for node in &mut model.nodes {
            node.descriptor.schema_source = Some("part1".to_string());
            node.descriptor.schema_version = Some(version.clone());

            let attr_path = node.attr_path.clone();
            let name = node
                .name
                .clone()
                .or_else(|| attr_path.last().cloned())
                .unwrap_or_default();
            let value_text = node.value_text.clone().unwrap_or_default();
            let trimmed = value_text.trim();
            let source_form = node
                .descriptor
                .source_form
                .clone()
                .or_else(|| infer_source_form(trimmed));

            if let Some(form) = &source_form {
                if node.descriptor.source_form.is_none() {
                    node.descriptor.source_form = Some(form.clone());
                }
            }

            if node.is_container() {
                if name == "system" || attr_path.iter().any(|part| self.is_system(part)) {
                    node.descriptor.value_kind = Some("systemString".to_string());
                    node.descriptor.selection_policy = Some("suggestions".to_string());
                    node.descriptor.choices = self.system_choices();
                    node.descriptor.raw_fallback = true;
                    node.descriptor.validation = Some("catalog_membership".to_string());
                }
                continue;
            }

            if !node.is_field_row() {
                continue;
            }

            let mut specific = false;

            if trimmed == "true"
                || trimmed == "false"
                || source_form.as_deref() == Some("literal_bool")
                || node.descriptor.value_kind.as_deref() == Some("bool")
            {
                node.descriptor.value_kind = Some("bool".to_string());
                node.descriptor.selection_policy = Some("closed_enum".to_string());
                node.descriptor.choices = vec![
                    Choice::new("true", "true")
                        .source("part1")
                        .version(version.clone()),
                    Choice::new("false", "false")
                        .source("part1")
                        .version(version.clone()),
                ];
                node.descriptor.raw_fallback = false;
                node.descriptor.validation = Some("static_syntax".to_string());
                specific = true;
            }

            if name == "type" && attr_path.iter().any(|part| part == "apps") {
                node.descriptor.value_kind = Some("enum".to_string());
                node.descriptor.selection_policy = Some("closed_enum".to_string());
                node.descriptor.choices = self.choices_from(&self.catalog.app_types, false);
                node.descriptor.raw_fallback = false;
                node.descriptor.validation = Some("catalog_membership".to_string());
                specific = true;
            } else if name == "type" && attr_path.first().map(String::as_str) == Some("inputs") {
                node.descriptor.value_kind = Some("enum".to_string());
                node.descriptor.selection_policy = Some("closed_enum".to_string());
                node.descriptor.choices = self.choices_from(&self.catalog.flake_ref_types, false);
                node.descriptor.raw_fallback = false;
                node.descriptor.validation = Some("catalog_membership".to_string());
                specific = true;
            } else if name == "type"
                && attr_path
                    .iter()
                    .any(|part| part == "options" || part == "config")
            {
                node.descriptor.value_kind = Some("optionPath".to_string());
                node.descriptor.selection_policy = Some("suggestions".to_string());
                node.descriptor.choices = self.lib_type_choices();
                node.descriptor.raw_fallback = true;
                node.descriptor.validation = Some("catalog_membership".to_string());
                specific = true;
            }

            if name == "url" && attr_path.first().map(String::as_str) == Some("inputs") {
                node.descriptor.value_kind = Some("flakeRef".to_string());
                node.descriptor.selection_policy = Some("suggestions".to_string());
                node.descriptor.choices = self.flake_ref_choices();
                node.descriptor.raw_fallback = true;
                node.descriptor.validation = Some("static_syntax".to_string());
                specific = true;
            }

            if name == "ref" {
                node.descriptor.value_kind = Some("string".to_string());
                node.descriptor.selection_policy = Some("suggestions".to_string());
                node.descriptor.raw_fallback = true;
                node.descriptor.validation = Some("static_syntax".to_string());
                specific = true;
            } else if name == "follows" {
                node.descriptor.value_kind = Some("string".to_string());
                node.descriptor.selection_policy = Some("suggestions".to_string());
                node.descriptor.choices = self.choices_from(&known_inputs, false);
                node.descriptor.raw_fallback = true;
                node.descriptor.validation = Some("static_syntax".to_string());
                specific = true;
            }

            if name == "rev" || name == "narHash" {
                node.descriptor.value_kind = Some("hash".to_string());
                node.descriptor.selection_policy = Some("raw_text".to_string());
                node.descriptor.raw_fallback = true;
                node.descriptor.validation = Some("static_syntax".to_string());
                specific = true;
            }

            let attr_path_has_system = attr_path.iter().any(|part| self.is_system(part));
            let trimmed_unquoted = trimmed
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'))
                .unwrap_or(trimmed);
            if name == "system"
                || (!specific && attr_path_has_system && self.is_system(trimmed_unquoted))
            {
                node.descriptor.value_kind = Some("systemString".to_string());
                node.descriptor.selection_policy = Some("suggestions".to_string());
                node.descriptor.choices = self.system_choices();
                node.descriptor.raw_fallback = true;
                node.descriptor.validation = Some("catalog_membership".to_string());
                specific = true;
            }

            if name == "package"
                && attr_path
                    .iter()
                    .any(|part| part == "options" || part == "config")
            {
                node.descriptor.value_kind = Some("packageRef".to_string());
                node.descriptor.selection_policy = Some("suggestions".to_string());
                node.descriptor.raw_fallback = true;
                node.descriptor.validation = Some("static_syntax".to_string());
                specific = true;
            }

            if !specific {
                let is_nix_path = source_form.as_deref() == Some("nix_path")
                    || matches!(
                        node.descriptor.value_kind.as_deref(),
                        Some("nixPath") | Some("path")
                    )
                    || trimmed.starts_with("./")
                    || trimmed.starts_with("../")
                    || trimmed.starts_with('/')
                    || trimmed.starts_with('<');
                let is_string_path = matches!(
                    source_form.as_deref(),
                    Some("quoted_string") | Some("indented_string")
                ) && looks_like_path_text(trimmed);
                if is_nix_path {
                    node.descriptor.value_kind = Some("nixPath".to_string());
                    node.descriptor.selection_policy = Some("file_picker".to_string());
                    node.descriptor.raw_fallback = true;
                    node.descriptor.validation = Some("static_syntax".to_string());
                } else if is_string_path {
                    node.descriptor.value_kind = Some("stringPath".to_string());
                    node.descriptor.selection_policy = Some("file_picker".to_string());
                    node.descriptor.raw_fallback = true;
                    node.descriptor.validation = Some("static_syntax".to_string());
                } else if trimmed.starts_with('[')
                    || source_form.as_deref() == Some("list_literal")
                    || node.descriptor.value_kind.as_deref() == Some("list")
                {
                    if node.descriptor.value_kind.is_none() {
                        node.descriptor.value_kind = Some("list".to_string());
                    }
                    node.descriptor.ordering = Some("ordered".to_string());
                    if node.descriptor.selection_policy.is_none() {
                        node.descriptor.selection_policy = Some("raw_expression".to_string());
                    }
                    node.descriptor.raw_fallback = true;
                } else if matches!(
                    source_form.as_deref(),
                    Some("quoted_string") | Some("indented_string")
                ) || trimmed.starts_with('"')
                    || trimmed.starts_with("''")
                {
                    if node.descriptor.value_kind.is_none() {
                        node.descriptor.value_kind = Some("string".to_string());
                    }
                    if node.descriptor.selection_policy.is_none() {
                        node.descriptor.selection_policy = Some("raw_text".to_string());
                    }
                    node.descriptor.raw_fallback = true;
                } else if !trimmed.is_empty() {
                    if node.descriptor.value_kind.is_none() {
                        node.descriptor.value_kind = Some("expression".to_string());
                    }
                    if node.descriptor.selection_policy.is_none() {
                        node.descriptor.selection_policy = Some("raw_expression".to_string());
                    }
                    node.descriptor.raw_fallback = true;
                }
            }
        }
    }

    pub fn choices_for(&self, model: &DocumentModel, node: &ModelNode) -> Vec<Choice> {
        if !node.descriptor.choices.is_empty() {
            return node.descriptor.choices.clone();
        }
        let attr_path = &node.attr_path;
        let name = node
            .name
            .clone()
            .or_else(|| attr_path.last().cloned())
            .unwrap_or_default();
        let trimmed = node.value_text.as_deref().unwrap_or("").trim();
        if name == "system" || attr_path.iter().any(|part| self.is_system(part)) {
            return self.system_choices();
        }
        if name == "type" && attr_path.iter().any(|part| part == "apps") {
            return self.choices_from(&self.catalog.app_types, false);
        }
        if name == "type"
            && attr_path
                .iter()
                .any(|part| part == "options" || part == "config")
        {
            return self.lib_type_choices();
        }
        if name == "type" && attr_path.first().map(String::as_str) == Some("inputs") {
            return self.choices_from(&self.catalog.flake_ref_types, false);
        }
        if name == "url" && attr_path.first().map(String::as_str) == Some("inputs") {
            return self.flake_ref_choices();
        }
        if name == "follows" {
            let known = collect_known_inputs(model);
            return self.choices_from(&known, false);
        }
        if node.descriptor.value_kind.as_deref() == Some("systemString")
            || node.kind == "systemString"
        {
            return self.system_choices();
        }
        if node.descriptor.value_kind.as_deref() == Some("flakeRef") {
            return self.flake_ref_choices();
        }
        if node.descriptor.value_kind.as_deref() == Some("optionPath") {
            return self.lib_type_choices();
        }
        if trimmed == "true"
            || trimmed == "false"
            || node.descriptor.value_kind.as_deref() == Some("bool")
            || node.kind == "bool"
            || node.kind == "literal_bool"
        {
            return vec![
                Choice::new("true", "true")
                    .source("part1")
                    .version(self.catalog.version.clone()),
                Choice::new("false", "false")
                    .source("part1")
                    .version(self.catalog.version.clone()),
            ];
        }
        Vec::new()
    }

    fn is_system(&self, value: &str) -> bool {
        self.catalog.systems.iter().any(|system| system == value)
    }

    fn choices_from(&self, values: &[String], lib_types: bool) -> Vec<Choice> {
        values
            .iter()
            .map(|value| {
                let text = if lib_types {
                    format!("lib.types.{value}")
                } else {
                    value.clone()
                };
                Choice::new(text.clone(), text)
                    .source("part1")
                    .version(self.catalog.version.clone())
            })
            .collect()
    }

    fn system_choices(&self) -> Vec<Choice> {
        self.choices_from(&self.catalog.systems, false)
    }

    fn lib_type_choices(&self) -> Vec<Choice> {
        self.choices_from(&self.catalog.lib_types, true)
    }

    fn flake_ref_choices(&self) -> Vec<Choice> {
        let examples = if self.catalog.flake_ref_examples.is_empty() {
            vec![
                "github:NixOS/nixpkgs/nixos-unstable".to_string(),
                "path:./...".to_string(),
                "github:owner/repo/ref".to_string(),
            ]
        } else {
            self.catalog.flake_ref_examples.clone()
        };
        self.choices_from(&examples, false)
    }
}

fn collect_known_inputs(model: &DocumentModel) -> Vec<String> {
    let mut inputs = Vec::new();
    let root = model.root_node();
    let sources: Vec<&ModelNode> = match root {
        Some(root) => vec![root],
        None => model.nodes.iter().collect(),
    };
    for node in sources {
        for tag in &node.tags {
            if let Some(input) = tag.strip_prefix("flake_input:") {
                if !inputs.iter().any(|existing| existing == input) {
                    inputs.push(input.to_string());
                }
            }
        }
    }
    inputs.sort();
    inputs
}

fn infer_source_form(trimmed: &str) -> Option<String> {
    if trimmed.is_empty() {
        return None;
    }
    if trimmed == "true" || trimmed == "false" {
        return Some("literal_bool".to_string());
    }
    if trimmed.starts_with("''") {
        return Some("indented_string".to_string());
    }
    if trimmed.starts_with('"') {
        return Some("quoted_string".to_string());
    }
    if trimmed.starts_with('[') {
        return Some("list_literal".to_string());
    }
    if trimmed.starts_with('{') {
        return Some("attrset_container".to_string());
    }
    if trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || trimmed.starts_with('/')
        || trimmed.starts_with('<')
    {
        return Some("nix_path".to_string());
    }
    if trimmed.parse::<i64>().is_ok() || trimmed.parse::<f64>().is_ok() {
        return Some("literal_number".to_string());
    }
    Some("expression".to_string())
}

fn looks_like_path_text(trimmed: &str) -> bool {
    let inner = if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else if trimmed.starts_with("''") && trimmed.ends_with("''") && trimmed.len() >= 4 {
        &trimmed[2..trimmed.len() - 2]
    } else {
        trimmed
    };
    let inner = inner.trim();
    if inner.is_empty() || inner.chars().any(char::is_whitespace) {
        return false;
    }
    if inner.contains(':') {
        return false;
    }
    inner.starts_with("./")
        || inner.starts_with("../")
        || inner.starts_with('/')
        || inner.ends_with(".nix")
        || inner.contains('/')
}
