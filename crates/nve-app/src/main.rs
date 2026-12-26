use nve_core::{debug_tree, Workspace};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const INDEX_HTML: &str = include_str!("../../../ui/index.html");
const APP_JS: &str = include_str!("../../../ui/app.js");
const STYLE_CSS: &str = include_str!("../../../ui/style.css");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && matches!(args[1].as_str(), "--version" | "-V" | "version") {
        println!("nix-visual-editor {}", nve_core::version());
        return;
    }
    if args.len() >= 2 && args[1] == "model" {
        let target = args.get(2).map(String::as_str).unwrap_or("flake.nix");
        match resolve_model_target(target) {
            Ok((root, rel)) => match nve_core::model_file(&root, &rel) {
                Ok(model) => match serde_json::to_string_pretty(&model) {
                    Ok(json) => println!("{json}"),
                    Err(err) => fail(&format!("serialize model: {err}")),
                },
                Err(err) => fail(&err),
            },
            Err(err) => fail(&err),
        }
        return;
    }
    if args.len() >= 2 && args[1] == "tree" {
        let target = args.get(2).map(String::as_str).unwrap_or("flake.nix");
        match fs::read_to_string(target) {
            Ok(source) => print!("{}", debug_tree(&source)),
            Err(err) => fail(&format!("read {target}: {err}")),
        }
        return;
    }
    if args.len() >= 2 && matches!(args[1].as_str(), "overview" | "lock") {
        let root = PathBuf::from(args.get(2).map(String::as_str).unwrap_or("."));
        let result = if args[1] == "overview" {
            nve_core::file_overview(&root).and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
        } else {
            nve_core::lock_graph(&root).and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
        };
        match result {
            Ok(value) => match serde_json::to_string_pretty(&value) {
                Ok(json) => println!("{json}"),
                Err(err) => fail(&format!("serialize: {err}")),
            },
            Err(err) => fail(&err),
        }
        return;
    }

    let root = if args.len() >= 2 && args[1] != "serve" {
        PathBuf::from(&args[1])
    } else {
        PathBuf::from(args.get(2).map(String::as_str).unwrap_or("."))
    };
    let root = if root.is_file() {
        root.parent().map(Path::to_path_buf).unwrap_or(root)
    } else {
        root
    };
    if let Err(err) = serve(root) {
        fail(&err);
    }
}

fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(1);
}

fn resolve_model_target(target: &str) -> Result<(PathBuf, String), String> {
    let path = PathBuf::from(target);
    if path.is_absolute() {
        let parent = path
            .parent()
            .ok_or_else(|| "absolute path has no parent".to_string())?
            .to_path_buf();
        let name = path
            .file_name()
            .ok_or_else(|| "path has no file name".to_string())?
            .to_string_lossy()
            .to_string();
        Ok((parent, name))
    } else {
        Ok((PathBuf::from("."), target.to_string()))
    }
}

fn serve(root: PathBuf) -> Result<(), String> {
    let state = Arc::new(Mutex::new(Workspace::new(root)));
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind: {e}"))?;
    let addr = listener.local_addr().map_err(|e| format!("local_addr: {e}"))?;
    let url = format!("http://{addr}/");
    println!("nix-visual-editor UI: {url}");
    let _ = std::io::stdout().flush();

    if std::env::var_os("NVE_NO_OPEN").is_none()
        && (std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some())
    {
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
    }

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    let _ = handle_connection(stream, state);
                });
            }
            Err(err) => eprintln!("connection error: {err}"),
        }
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, state: Arc<Mutex<Workspace>>) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end;
    loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(pos) = find_subslice(&buffer, b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buffer.len() > 1024 * 1024 {
            return write_response(&mut stream, 400, "application/json", b"{\"error\":\"request too large\"}");
        }
    }

    let header_text = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let mut content_length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = buffer[header_end..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(content_length.min(body.len()));

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let route = if method == "GET" {
        handle_get(path, query, &state)
    } else if method == "POST" {
        handle_post(path, &body, &state)
    } else {
        (405, "application/json".to_string(), json!({"error":"method not allowed"}).to_string())
    };

    let (status, content_type, payload) = route;
    write_response(&mut stream, status, &content_type, payload.as_bytes())
}

fn handle_get(path: &str, query: &str, state: &Arc<Mutex<Workspace>>) -> (u16, String, String) {
    match path {
        "/" => (200, "text/html; charset=utf-8".into(), INDEX_HTML.to_string()),
        "/app.js" => (200, "application/javascript; charset=utf-8".into(), APP_JS.to_string()),
        "/style.css" => (200, "text/css; charset=utf-8".into(), STYLE_CSS.to_string()),
        "/api/files" => {
            let workspace = state.lock().unwrap();
            match workspace.files() {
                Ok(files) => (
                    200,
                    "application/json".into(),
                    json!({"root": workspace.root().display().to_string(), "files": files}).to_string(),
                ),
                Err(err) => json_error(500, &err),
            }
        }
        "/api/model" => {
            let Some(file) = query_param(query, "file") else {
                return json_error(400, "missing file parameter");
            };
            let workspace = state.lock().unwrap();
            match workspace.model(&file) {
                Ok(model) => json_ok(&model),
                Err(err) => json_error(404, &err),
            }
        }
        "/api/overview" => {
            let workspace = state.lock().unwrap();
            match workspace.overview() {
                Ok(value) => json_ok(&value),
                Err(err) => json_error(500, &err),
            }
        }
        "/api/lock" => {
            let workspace = state.lock().unwrap();
            match workspace.lock() {
                Ok(value) => json_ok(&value),
                Err(err) => json_error(500, &err),
            }
        }
        _ => json_error(404, "not found"),
    }
}

fn handle_post(path: &str, body: &[u8], state: &Arc<Mutex<Workspace>>) -> (u16, String, String) {
    let value: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(err) => return json_error(400, &format!("invalid JSON: {err}")),
    };
    let string = |key: &str| -> Option<String> {
        value.get(key).and_then(|v| v.as_str()).map(|s| s.to_string())
    };
    let mut workspace = state.lock().unwrap();
    match path {
        "/api/edit" => {
            let Some(file) = string("file") else { return json_error(400, "missing file"); };
            let Some(hash) = string("base_hash") else { return json_error(400, "missing base_hash"); };
            let Some(field_id) = string("field_id") else { return json_error(400, "missing field_id"); };
            let Some(replacement) = string("replacement") else { return json_error(400, "missing replacement"); };
            match workspace.edit_field(&file, &hash, &field_id, &replacement) {
                Ok(model) => json_ok(&model),
                Err(err) => {
                    let status = if err.contains("changed on disk") { 409 } else { 400 };
                    json_error(status, &err)
                }
            }
        }
        "/api/add_field" => {
            let Some(file) = string("file") else { return json_error(400, "missing file"); };
            let Some(hash) = string("base_hash") else { return json_error(400, "missing base_hash"); };
            let Some(container_id) = string("container_id") else { return json_error(400, "missing container_id"); };
            let Some(name) = string("name") else { return json_error(400, "missing name"); };
            let Some(value) = string("value") else { return json_error(400, "missing value"); };
            match workspace.add_field(&file, &hash, &container_id, &name, &value) {
                Ok(model) => json_ok(&model),
                Err(err) => {
                    let status = if err.contains("changed on disk") { 409 } else { 400 };
                    json_error(status, &err)
                }
            }
        }
        "/api/delete_field" => {
            let Some(file) = string("file") else { return json_error(400, "missing file"); };
            let Some(hash) = string("base_hash") else { return json_error(400, "missing base_hash"); };
            let Some(field_id) = string("field_id") else { return json_error(400, "missing field_id"); };
            match workspace.delete_field(&file, &hash, &field_id) {
                Ok(model) => json_ok(&model),
                Err(err) => {
                    let status = if err.contains("changed on disk") { 409 } else { 400 };
                    json_error(status, &err)
                }
            }
        }
        "/api/raw" => {
            let Some(file) = string("file") else { return json_error(400, "missing file"); };
            let Some(hash) = string("base_hash") else { return json_error(400, "missing base_hash"); };
            let Some(source) = string("source") else { return json_error(400, "missing source"); };
            match workspace.edit_raw(&file, &hash, &source) {
                Ok(model) => json_ok(&model),
                Err(err) => {
                    let status = if err.contains("changed on disk") { 409 } else { 400 };
                    json_error(status, &err)
                }
            }
        }
        "/api/undo" => {
            let Some(file) = string("file") else { return json_error(400, "missing file"); };
            match workspace.undo(&file) {
                Ok(model) => json_ok(&model),
                Err(err) => json_error(400, &err),
            }
        }
        "/api/redo" => {
            let Some(file) = string("file") else { return json_error(400, "missing file"); };
            match workspace.redo(&file) {
                Ok(model) => json_ok(&model),
                Err(err) => json_error(400, &err),
            }
        }
        _ => json_error(404, "not found"),
    }
}

fn json_ok<T: serde::Serialize>(value: &T) -> (u16, String, String) {
    match serde_json::to_string(value) {
        Ok(body) => (200, "application/json".into(), body),
        Err(err) => json_error(500, &format!("serialize: {err}")),
    }
}

fn json_error(status: u16, message: &str) -> (u16, String, String) {
    (
        status,
        "application/json".into(),
        json!({"error": message}).to_string(),
    )
}

fn write_response(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        500 => "Internal Server Error",
        _ => "Response",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(url_decode(v));
        }
    }
    None
}

fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        match bytes[idx] {
            b'%' if idx + 2 < bytes.len() => {
                if let Ok(value) = u8::from_str_radix(&input[idx + 1..idx + 3], 16) {
                    out.push(value);
                    idx += 3;
                    continue;
                }
                out.push(bytes[idx]);
                idx += 1;
            }
            b'+' => {
                out.push(b' ');
                idx += 1;
            }
            byte => {
                out.push(byte);
                idx += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}
