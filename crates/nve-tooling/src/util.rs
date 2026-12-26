use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const MAX_CAPTURE_BYTES: usize = 256 * 1024;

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

pub fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    let mut output = input[..end].to_string();
    output.push_str("\n[output truncated]");
    output
}

/// Lexically normalize a repository-relative path, preserving leading `..`
/// components when a path escapes the repository root.
pub fn normalize_rel_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let normalized = path.replace('\\', "/");
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if matches!(parts.last(), Some(last) if *last != "..") {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

pub fn normalize_join(base_dir: &str, rel: &str) -> String {
    let rel = rel.replace('\\', "/");
    if rel.starts_with('/') {
        return normalize_rel_path(rel.trim_start_matches('/'));
    }
    if base_dir.is_empty() {
        normalize_rel_path(&rel)
    } else {
        normalize_rel_path(&format!("{base_dir}/{rel}"))
    }
}

pub fn parent_rel(file: &str) -> String {
    match file.rfind('/') {
        Some(index) => file[..index].to_string(),
        None => String::new(),
    }
}

pub fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

pub fn is_skipped_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "target" | "result" | ".direnv" | "node_modules"
    ) || name.starts_with('.')
}

/// Copy a repository tree to a temporary directory, skipping VCS/build/hidden
/// directories and symlinks. Relative paths are preserved.
pub fn copy_repo_tree(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|err| format!("create {}: {err}", dst.display()))?;
    copy_dir_recursive(src, dst)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(src).map_err(|err| format!("read {}: {err}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("read entry in {}: {err}", src.display()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let file_type = entry
            .file_type()
            .map_err(|err| format!("file type {}: {err}", entry.path().display()))?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if is_skipped_dir(&name) {
                continue;
            }
            let next_dst = dst.join(&*name);
            std::fs::create_dir_all(&next_dst)
                .map_err(|err| format!("create {}: {err}", next_dst.display()))?;
            copy_dir_recursive(&entry.path(), &next_dst)?;
        } else if file_type.is_file() {
            if is_sensitive_file(&name) {
                continue;
            }
            let next_dst = dst.join(&*name);
            std::fs::copy(entry.path(), &next_dst)
                .map_err(|err| format!("copy {}: {err}", entry.path().display()))?;
        }
    }
    Ok(())
}

fn is_sensitive_file(name: &str) -> bool {
    name.starts_with('.')
        || name.ends_with(".age")
        || name.ends_with(".key")
        || name.ends_with(".pem")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
}

pub fn unique_temp_dir(prefix: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "{prefix}-{}-{}-{}",
        std::process::id(),
        nanos,
        counter
    ))
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("no parent directory for {}", path.display()))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let temp = parent.join(format!(
        ".{file_name}.nve-tmp-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&temp, bytes).map_err(|err| format!("write {}: {err}", temp.display()))?;
    if let Err(err) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(format!(
            "rename {} to {}: {err}",
            temp.display(),
            path.display()
        ));
    }
    Ok(())
}

/// A small line-based diff suitable for lock update previews.
pub fn line_diff(old: &str, new: &str, label: &str) -> String {
    if old == new {
        return format!("{label}: no changes\n");
    }
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let mut prefix = 0;
    while prefix < old_lines.len()
        && prefix < new_lines.len()
        && old_lines[prefix] == new_lines[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_lines.len().saturating_sub(prefix)
        && suffix < new_lines.len().saturating_sub(prefix)
        && old_lines[old_lines.len() - 1 - suffix] == new_lines[new_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_end = old_lines.len() - suffix;
    let new_end = new_lines.len() - suffix;
    let mut out = String::new();
    out.push_str(&format!("--- a/{label}\n+++ b/{label}\n"));
    out.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        prefix + 1,
        old_end.saturating_sub(prefix),
        prefix + 1,
        new_end.saturating_sub(prefix)
    ));
    for line in &old_lines[prefix..old_end] {
        out.push('-');
        out.push_str(line);
        out.push('\n');
    }
    for line in &new_lines[prefix..new_end] {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    truncate_utf8(&out, MAX_CAPTURE_BYTES)
}
