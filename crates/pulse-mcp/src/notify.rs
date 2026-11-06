//! MCP progress / logging notifications on stdout.
use serde_json::{json, Value};
use std::io::{self, Write};
use std::sync::Mutex;

static STDOUT: Mutex<()> = Mutex::new(());

pub(crate) type ProgressToken = Option<Value>;

pub(crate) fn emit_notification(method: &str, params: Value) {
    let payload = json!({
        "jsonrpc": "2.0",
        "method": method,
        "params": params
    });
    let _lock = STDOUT.lock();
    let mut stdout = io::stdout();
    let _ = writeln!(stdout, "{payload}");
    let _ = stdout.flush();
}

pub(crate) fn emit_progress(token: &ProgressToken, progress: u64, total: Option<u64>, message: &str) {
    let Some(token) = token else { return };
    let mut params = json!({
        "progressToken": token,
        "progress": progress,
        "message": message
    });
    if let Some(total) = total {
        params["total"] = json!(total);
    }
    emit_notification("notifications/progress", params);
}

pub(crate) fn progress_token_from_message(message: &Value) -> ProgressToken {
    message
        .pointer("/params/_meta/progressToken")
        .or_else(|| message.pointer("/params/arguments/_meta/progressToken"))
        .cloned()
}
