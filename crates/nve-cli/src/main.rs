use nve_edit::Workspace;
use nve_tooling::{
    ActionRunner, EvaluationPolicy, EvaluationRequest, EvaluationService, NixdService,
    SchemaRuntime,
};
use std::io::Read;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => {}
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first().map(String::as_str) else {
        return Err(usage());
    };
    match command {
        "-h" | "--help" | "help" => {
            println!("{}", usage());
            Ok(())
        }
        "model" => {
            let path = args
                .get(1)
                .ok_or_else(|| "usage: nve-cli model <path>".to_string())?;
            let source =
                std::fs::read_to_string(path).map_err(|err| format!("read {path}: {err}"))?;
            let mut model = nve_syntax::parse_document(path, &source);
            SchemaRuntime::load_builtin().enrich(&mut model);
            print_json(&model)
        }
        "model-file" => {
            let root = args.get(1).map(String::as_str).unwrap_or(".");
            let file = args
                .get(2)
                .ok_or_else(|| "usage: nve-cli model-file <root> <file>".to_string())?;
            let model = nve_syntax::model_file(Path::new(root), file)?;
            let mut model = model;
            SchemaRuntime::load_builtin().enrich(&mut model);
            print_json(&model)
        }
        "overview" => {
            let root = args.get(1).map(String::as_str).unwrap_or(".");
            let overview = nve_tooling::file_overview(Path::new(root))?;
            print_json(&overview)
        }
        "lock" => {
            let root = args.get(1).map(String::as_str).unwrap_or(".");
            let lock = nve_tooling::lock_graph(Path::new(root))?;
            print_json(&lock)
        }
        "list" => {
            let root = args.get(1).map(String::as_str).unwrap_or(".");
            let files = nve_tooling::list_files(Path::new(root))?;
            print_json(&serde_json::json!({ "root": root, "files": files }))
        }
        "action-specs" => {
            let root = args.get(1).map(String::as_str).unwrap_or(".");
            let runner = ActionRunner::new(root);
            print_json(&runner.specs())
        }
        "action" => {
            let root = args
                .get(1)
                .ok_or_else(|| "usage: nve-cli action <root> <id> [--confirm]".to_string())?;
            let id = args
                .get(2)
                .ok_or_else(|| "usage: nve-cli action <root> <id> [--confirm]".to_string())?;
            let confirmed = args.iter().skip(3).any(|arg| arg == "--confirm");
            let runner = ActionRunner::new(root);
            let result = runner.run(id, confirmed)?;
            print_json(&result)
        }
        "evaluate" => {
            let root = args.get(1).ok_or_else(|| {
                "usage: nve-cli evaluate <root> <attr> [--pure] [--ifd] [--network]".to_string()
            })?;
            let attr = args.get(2).cloned();
            let policy = EvaluationPolicy {
                pure: args.iter().skip(3).any(|arg| arg == "--pure"),
                allow_ifd: args.iter().skip(3).any(|arg| arg == "--ifd"),
                allow_network: args.iter().skip(3).any(|arg| arg == "--network"),
                store_mode: None,
                environment: Vec::new(),
            };
            let request = EvaluationRequest {
                root: PathBuf::from(root),
                attr,
                system: Some("x86_64-linux".to_string()),
                arguments: Vec::new(),
                policy,
                timeout_ms: Some(120_000),
            };
            let result = EvaluationService::new().evaluate(&request)?;
            print_json(&result)
        }
        "nixd-probe" => {
            let root = args.get(1).map(String::as_str).unwrap_or(".");
            let mut service = NixdService::new(root);
            let status = service.probe();
            print_json(&serde_json::json!({
                "status": status.status,
                "version": status.version,
                "detail": status.detail
            }))
        }
        "edit-field" => edit_command(args, "edit-field"),
        "add-field" => edit_command(args, "add-field"),
        "delete-field" => edit_command(args, "delete-field"),
        "rename-field" => edit_command(args, "rename-field"),
        "add-list-item" => edit_command(args, "add-list-item"),
        "remove-list-item" => edit_command(args, "remove-list-item"),
        "reorder-list-item" => edit_command(args, "reorder-list-item"),
        "set-comment" => edit_command(args, "set-comment"),
        "add-comment" => edit_command(args, "add-comment"),
        "delete-comment" => edit_command(args, "delete-comment"),
        "convert-flat-to-nested" => edit_command(args, "convert-flat-to-nested"),
        "convert-nested-to-flat" => edit_command(args, "convert-nested-to-flat"),
        "raw-edit" => edit_command(args, "raw-edit"),
        other => Err(format!("unknown command: {other}\n{}", usage())),
    }
}

fn edit_command(args: &[String], command: &str) -> Result<(), String> {
    let root = args
        .get(1)
        .ok_or_else(|| format!("usage: nve-cli {command} <root> <file> ..."))?;
    let file = args
        .get(2)
        .ok_or_else(|| format!("usage: nve-cli {command} <root> <file> ..."))?;
    let values: Vec<String> = args.iter().skip(3).cloned().collect();
    let flags: Vec<String> = values
        .iter()
        .filter(|value| value.starts_with("--"))
        .cloned()
        .collect();
    let operands: Vec<String> = values
        .iter()
        .filter(|value| !value.starts_with("--"))
        .cloned()
        .collect();

    let mut workspace = Workspace::new(root);
    let before = workspace.model(file)?;
    let base_hash = before.hash.clone();

    let mut model = match command {
        "edit-field" => {
            let field_id = operand(&operands, 0, command)?;
            let replacement = operand(&operands, 1, command)?;
            workspace.edit_field(file, &base_hash, field_id, replacement)?
        }
        "add-field" => {
            let container_id = operand(&operands, 0, command)?;
            let name = operand(&operands, 1, command)?;
            let value = operand(&operands, 2, command)?;
            workspace.add_field(file, &base_hash, container_id, name, value)?
        }
        "delete-field" => {
            let field_id = operand(&operands, 0, command)?;
            let delete_comments = flags.iter().any(|flag| flag == "--delete-comments");
            workspace.delete_field(file, &base_hash, field_id, delete_comments)?
        }
        "rename-field" => {
            let field_id = operand(&operands, 0, command)?;
            let new_name = operand(&operands, 1, command)?;
            workspace.rename_field(file, &base_hash, field_id, new_name)?
        }
        "add-list-item" => {
            let list_id = operand(&operands, 0, command)?;
            let value = operand(&operands, 1, command)?;
            workspace.add_list_item(file, &base_hash, list_id, value)?
        }
        "remove-list-item" => {
            let item_id = operand(&operands, 0, command)?;
            workspace.remove_list_item(file, &base_hash, item_id)?
        }
        "reorder-list-item" => {
            let list_id = operand(&operands, 0, command)?;
            let from = operand(&operands, 1, command)?
                .parse::<usize>()
                .map_err(|err| format!("invalid from index: {err}"))?;
            let to = operand(&operands, 2, command)?
                .parse::<usize>()
                .map_err(|err| format!("invalid to index: {err}"))?;
            workspace.reorder_list_item(file, &base_hash, list_id, from, to)?
        }
        "set-comment" => {
            let node_id = operand(&operands, 0, command)?;
            let comment = operand(&operands, 1, command)?;
            workspace.set_comment(file, &base_hash, node_id, comment)?
        }
        "add-comment" => {
            let node_id = operand(&operands, 0, command)?;
            let comment = operand(&operands, 1, command)?;
            workspace.add_comment(file, &base_hash, node_id, comment)?
        }
        "delete-comment" => {
            let node_id = operand(&operands, 0, command)?;
            workspace.delete_comment(file, &base_hash, node_id)?
        }
        "convert-flat-to-nested" => {
            let field_id = operand(&operands, 0, command)?;
            workspace.convert_flat_to_nested(file, &base_hash, field_id)?
        }
        "convert-nested-to-flat" => {
            let container_id = operand(&operands, 0, command)?;
            workspace.convert_nested_to_flat(file, &base_hash, container_id)?
        }
        "raw-edit" => {
            let source = if let Some(source) = operands.first() {
                source.clone()
            } else {
                let mut buffer = String::new();
                std::io::stdin()
                    .read_to_string(&mut buffer)
                    .map_err(|err| format!("read stdin: {err}"))?;
                buffer
            };
            workspace.edit_raw(file, &base_hash, &source)?
        }
        _ => return Err(format!("unsupported edit command: {command}")),
    };
    SchemaRuntime::load_builtin().enrich(&mut model);
    print_json(&model)
}

fn operand<'a>(operands: &'a [String], index: usize, command: &str) -> Result<&'a str, String> {
    operands
        .get(index)
        .map(String::as_str)
        .ok_or_else(|| format!("missing operand {index} for {command}"))
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|err| format!("json: {err}"))?;
    println!("{text}");
    Ok(())
}

fn usage() -> String {
    [
        "usage: nve-cli <command> [args]",
        "commands:",
        "  model <path>",
        "  model-file <root> <file>",
        "  overview [root]",
        "  lock [root]",
        "  list [root]",
        "  action-specs [root]",
        "  action <root> <id> [--confirm]",
        "  evaluate <root> [attr] [--pure] [--ifd] [--network]",
        "  nixd-probe [root]",
        "  edit-field <root> <file> <field_id> <replacement>",
        "  add-field <root> <file> <container_id> <name> <value>",
        "  delete-field <root> <file> <field_id> [--delete-comments]",
        "  rename-field <root> <file> <field_id> <new_name>",
        "  add-list-item <root> <file> <list_id> <value>",
        "  remove-list-item <root> <file> <item_id>",
        "  reorder-list-item <root> <file> <list_id> <from> <to>",
        "  set-comment <root> <file> <node_id> <comment>",
        "  add-comment <root> <file> <node_id> <comment>",
        "  delete-comment <root> <file> <node_id>",
        "  convert-flat-to-nested <root> <file> <field_id>",
        "  convert-nested-to-flat <root> <file> <container_id>",
        "  raw-edit <root> <file> [source]",
    ]
    .join("\n")
}
