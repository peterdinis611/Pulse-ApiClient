//! Pulse MCP stdio server library (Rust twin of Python `pulse_mcp`).
#![recursion_limit = "512"]

mod catalog;
mod last_run;
mod notify;
mod out_io;
mod prompts;
mod protocol;
mod resources;
mod state;
mod tools;
mod util;

pub use catalog::{
    all_catalog_tools, ANALYTICS_AND_VALIDATE_TOOLS, GIT_MEMORY_RAG_TOOLS, PREPARE_AND_SNIPPET_TOOLS,
    PYTHON_PARITY_TOOLS, STREAM_AND_CONTRACT_TOOLS, WORKSPACE_ENGINE_TOOLS,
};

use notify::progress_token_from_message;
use protocol::handle;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use tools::dispatch_tool;

/// Run the MCP stdio loop until stdin closes.
pub async fn serve() {
    pulse_log::init_from_env();
    pulse_log::info!("pulse.mcp", "stdio server ready");
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message.get("method").and_then(|v| v.as_str()) == Some("tools/call") {
            let id = message.get("id").cloned();
            let name = message
                .pointer("/params/name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let arguments = message
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or(json!({}));
            let progress = progress_token_from_message(&message);
            let result = dispatch_tool(name, &arguments, &progress).await;
            let _ = writeln!(
                stdout,
                "{}",
                json!({ "jsonrpc": "2.0", "id": id, "result": result })
            );
            let _ = stdout.flush();
            continue;
        }
        if let Some(outgoing) = handle(&message) {
            let _ = writeln!(stdout, "{outgoing}");
            let _ = stdout.flush();
        }
    }
}
