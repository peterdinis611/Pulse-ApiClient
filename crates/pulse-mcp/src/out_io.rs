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
    let path = PathBuf::from(raw);
    if path.is_file() {
        return Some(path);
    }
    None
}
