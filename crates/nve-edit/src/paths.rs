use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

pub fn normalize_abs(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut out = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(Path::new(std::path::MAIN_SEPARATOR_STR)),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
        }
    }
    out
}

fn canonical_or_normalized(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| normalize_abs(path))
}

pub fn path_inside_repo(path: &Path, root: &Path) -> bool {
    let child = canonical_or_normalized(path);
    let root = canonical_or_normalized(root);
    child.starts_with(&root)
}

/// Resolve a repository-relative path without allowing traversal, absolute
/// paths, or symlink escapes outside the repository root.
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty() {
        return Err("empty file path".to_string());
    }
    if rel.contains('\0') {
        return Err("file path contains NUL".to_string());
    }
    let parsed = Path::new(rel);
    if parsed.is_absolute() {
        return Err(format!("absolute path is not allowed: {rel}"));
    }
    let mut out = root.to_path_buf();
    let mut any_normal = false;
    for component in parsed.components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_string_lossy();
                if text == ".." || text == "." {
                    return Err(format!("invalid path component in {rel}"));
                }
                out.push(part);
                any_normal = true;
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("path escapes repository root: {rel}"));
            }
        }
    }
    if !any_normal {
        return Err(format!("invalid file path: {rel}"));
    }

    let root_canon = canonical_or_normalized(root);
    // Walk existing components to reject symlinks and symlink escapes.
    let mut cursor = PathBuf::from(root);
    for component in parsed.components() {
        if let Component::Normal(part) = component {
            cursor.push(part);
            match fs::symlink_metadata(&cursor) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return Err(format!("symlink is not allowed: {rel}"));
                    }
                    if cursor != out {
                        let canon =
                            fs::canonicalize(&cursor).unwrap_or_else(|_| normalize_abs(&cursor));
                        if !canon.starts_with(&root_canon) {
                            return Err(format!("path escapes repository root: {rel}"));
                        }
                    } else if meta.file_type().is_dir() || meta.file_type().is_file() {
                        let canon =
                            fs::canonicalize(&cursor).unwrap_or_else(|_| normalize_abs(&cursor));
                        if !canon.starts_with(&root_canon) {
                            return Err(format!("path escapes repository root: {rel}"));
                        }
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(format!("inspect {}: {err}", cursor.display())),
            }
        }
    }
    Ok(out)
}

pub fn is_secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == ".env"
        || lower.starts_with(".env.")
        || lower.ends_with(".key")
        || lower.ends_with(".age")
        || lower.ends_with(".pem")
        || lower.ends_with(".p12")
        || lower == "id_rsa"
        || lower == "id_ed25519"
        || lower.contains("secret")
        || lower.contains("credential")
}

pub fn is_skipped_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "target" | "result" | ".direnv" | "node_modules"
    ) || name.starts_with('.')
}

fn is_listed_file(name: &str) -> bool {
    if is_secret_name(name) {
        return false;
    }
    name == "flake.lock" || name.ends_with(".nix")
}

pub fn list_files(root: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    walk_files(root, Path::new(""), &mut files)?;
    files.sort();
    Ok(files)
}

fn walk_files(root: &Path, prefix: &Path, files: &mut Vec<String>) -> Result<(), String> {
    let dir = root.join(prefix);
    let entries =
        fs::read_dir(&dir).map_err(|err| format!("read directory {}: {err}", dir.display()))?;
    let mut names: Vec<(String, PathBuf, fs::FileType)> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|err| format!("read entry in {}: {err}", dir.display()))?;
        let file_type = entry
            .file_type()
            .map_err(|err| format!("file type {}: {err}", entry.path().display()))?;
        let name = entry.file_name().to_string_lossy().to_string();
        names.push((name, entry.path(), file_type));
    }
    names.sort_by(|left, right| left.0.cmp(&right.0));
    for (name, _path, file_type) in names {
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if is_skipped_dir(&name) {
                continue;
            }
            let child_prefix = prefix.join(&name);
            walk_files(root, &child_prefix, files)?;
        } else if file_type.is_file() {
            if !is_listed_file(&name) {
                continue;
            }
            let rel = prefix.join(&name);
            let rel_text = rel
                .components()
                .map(|component| component.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            if !rel_text.is_empty() {
                files.push(rel_text);
            }
        }
    }
    Ok(())
}

pub fn read_repo_source(root: &Path, file: &str) -> Result<String, String> {
    let file_name = Path::new(file)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| file.to_string());
    if is_secret_name(&file_name) {
        return Err(format!("refusing to read secret file: {file}"));
    }
    let path = safe_join(root, file)?;
    fs::read_to_string(&path).map_err(|err| format!("read {file}: {err}"))
}

pub fn disk_hash(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|bytes| sha256_hex(&bytes))
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("no parent directory for {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|err| format!("create {}: {err}", parent.display()))?;
    let existing_permissions = fs::metadata(path).ok().map(|meta| meta.permissions());
    let mut last_error = String::new();
    for _ in 0..8 {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            ".nve-tmp-{}-{}-{}",
            std::process::id(),
            counter,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let temp = parent.join(name);
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => file,
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                last_error = err.to_string();
                continue;
            }
            Err(err) => return Err(format!("create temp {}: {err}", temp.display())),
        };
        let write_result = (|| -> Result<(), String> {
            file.write_all(bytes)
                .map_err(|err| format!("write {}: {err}", temp.display()))?;
            file.sync_all()
                .map_err(|err| format!("sync {}: {err}", temp.display()))?;
            if let Some(permissions) = existing_permissions.clone() {
                fs::set_permissions(&temp, permissions)
                    .map_err(|err| format!("permissions {}: {err}", temp.display()))?;
            }
            Ok(())
        })();
        drop(file);
        if let Err(err) = write_result {
            let _ = fs::remove_file(&temp);
            return Err(err);
        }
        if let Err(err) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(format!(
                "rename {} to {}: {err}",
                temp.display(),
                path.display()
            ));
        }
        return Ok(());
    }
    Err(format!(
        "could not allocate temporary file in {}: {last_error}",
        parent.display()
    ))
}

fn outside_fallback(root: &Path, kind: &str, preferred: Option<PathBuf>) -> PathBuf {
    if let Some(candidate) = preferred {
        if !path_inside_repo(&candidate, root) {
            return candidate;
        }
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("nve-cache"));
    if !path_inside_repo(&base, root) {
        return base;
    }
    let temp = std::env::temp_dir().join(format!("nve-{kind}-{}", std::process::id()));
    if !path_inside_repo(&temp, root) {
        return temp;
    }
    std::env::temp_dir().join(format!("nve-{kind}-{}-fallback", std::process::id()))
}

pub fn journal_directory(root: &Path, configured: Option<PathBuf>) -> PathBuf {
    let preferred = configured.unwrap_or_else(|| {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .map(|base| base.join("nve").join("journal"))
            .unwrap_or_else(|| std::env::temp_dir().join("nve-journal"))
    });
    if !path_inside_repo(&preferred, root) {
        return preferred;
    }
    let fallback = std::env::temp_dir().join(format!("nve-journal-{}", std::process::id()));
    if !path_inside_repo(&fallback, root) {
        return fallback;
    }
    std::env::temp_dir().join(format!("nve-journal-{}-fallback", std::process::id()))
}

pub fn cache_base(root: &Path, configured: Option<PathBuf>) -> PathBuf {
    let preferred = configured.unwrap_or_else(|| {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("nve-cache"))
    });
    outside_fallback(root, "cache", Some(preferred))
}
