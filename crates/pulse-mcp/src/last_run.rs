//! Process + disk cache for the most recent collection run.
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;

static LAST_RUN: Mutex<Option<Value>> = Mutex::new(None);

fn last_run_path() -> PathBuf {
    if let Ok(root) = std::env::var("PULSE_WORKSPACE") {
        return PathBuf::from(root).join(".pulse").join("last-run.json");
    }
    if let Ok(out) = std::env::var("PULSE_OUT") {
        return PathBuf::from(out).join("last-run.json");
    }
    PathBuf::from("pulse-last-run.json")
}

pub(crate) fn save_last_run(result: &Value) {
    if let Ok(mut guard) = LAST_RUN.lock() {
        *guard = Some(result.clone());
    }
    let path = last_run_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(result) {
        let _ = std::fs::write(path, text);
    }
}

pub(crate) fn load_last_run() -> Option<Value> {
    if let Ok(guard) = LAST_RUN.lock() {
        if let Some(value) = guard.as_ref() {
            return Some(value.clone());
        }
    }
    let path = last_run_path();
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}
