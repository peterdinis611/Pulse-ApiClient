//! Write MCP-generated artifacts under PULSE_OUT or workspace `.pulse/out`.
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(crate) fn out_dir() -> PathBuf {
    if let Ok(out) = std::env::var("PULSE_OUT") {
        return PathBuf::from(out);
    }
    if let Ok(root) = std::env::var("PULSE_WORKSPACE") {
        return PathBuf::from(root).join(".pulse").join("out");
    }
    PathBuf::from(".pulse-out")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() || ch == '/' {
            if !out.ends_with('-') {
                out.push('-');
            }
        }
    }
    let trimmed = out.trim_matches('-').to_lowercase();
    if trimmed.is_empty() {
        "pulse".into()
    } else {
        trimmed
    }
}

pub(crate) fn write_out_json(payload: &Value, name: &str) -> Result<PathBuf, String> {
    let dir = out_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", slug(name)));
    let text = serde_json::to_string_pretty(payload).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

pub(crate) fn write_out_text(text: &str, name: &str, suffix: &str) -> Result<PathBuf, String> {
    let dir = out_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let suffix = if suffix.starts_with('.') {
        suffix.to_string()
    } else {
        format!(".{suffix}")
    };
    let path = dir.join(format!("{}{suffix}", slug(name)));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

pub(crate) fn read_json_file(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e == "yaml" || e == "yml")
    {
        serde_yaml::from_str(&text).map_err(|e| e.to_string())
    } else {
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }
}

pub(crate) fn resolve_path(raw: &str) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    if path.is_file() {
        return Some(path);
    }
    let repo_relative = repo_root().join(raw);
    if repo_relative.is_file() {
        return Some(repo_relative);
    }
    None
}

pub(crate) fn safe_out_file(name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.contains('\0') {
        return Err("Invalid output file name".into());
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err("Nested or parent paths are not allowed".into());
    }
    let base = out_dir();
    let base_abs = if base.is_absolute() {
        base
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(base)
    };
    let candidate = base_abs.join(name);
    if !candidate.starts_with(&base_abs) {
        return Err("Path escapes output directory".into());
    }
    let candidate_abs = std::fs::canonicalize(&candidate).map_err(|_| "Output file not found")?;
    let base_canon = std::fs::canonicalize(&base_abs).unwrap_or(base_abs);
    if !candidate_abs.starts_with(&base_canon) {
        return Err("Path escapes output directory".into());
    }
    if !candidate_abs.is_file() {
        return Err("Output file not found".into());
    }
    Ok(candidate_abs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn safe_out_file_rejects_parent_segments() {
        assert!(safe_out_file("../secret.txt").is_err());
        assert!(safe_out_file("a/../../b.txt").is_err());
    }

    #[test]
    fn safe_out_file_allows_existing_file_in_out_dir() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!("pulse-out-test-{unique}"));
        std::fs::create_dir_all(&base).expect("create base dir");
        std::env::set_var("PULSE_OUT", &base);
        let file = base.join("ok.json");
        std::fs::write(&file, "{}").expect("write file");
        let resolved = safe_out_file("ok.json").expect("resolve file");
        assert_eq!(
            resolved,
            std::fs::canonicalize(&file).expect("canonical output file")
        );
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir_all(&base);
    }
}
