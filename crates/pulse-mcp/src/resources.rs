//! MCP resources for the Git workspace + last-run.
use crate::last_run::load_last_run;
use crate::out_io::{out_dir, safe_out_file};
use crate::util::{find_saved, workspace_root};
use pulse_core::git_status;
use pulse_core::list_facts;
use pulse_core::summarize_run_value;
use pulse_core::workspace_fs::{list_pending, load_workspace, read_agent_history};
use serde_json::{json, Value};

pub(crate) fn workspace_resources(root: &str) -> Vec<Value> {
    let mut resources = vec![
        json!({"uri": "pulse://last-run", "name": "last-run", "mimeType": "application/json", "description": "Most recent collection run"}),
        json!({"uri": "pulse://last-run/full", "name": "last-run-full", "mimeType": "application/json", "description": "Full most recent collection run payload"}),
        json!({"uri": "pulse://logs", "name": "logs", "mimeType": "application/json", "description": "Recent pulse-log ring buffer"}),
        json!({"uri": "pulse://workspace/requests", "name": "workspace-requests", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/environments", "name": "workspace-environments", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/history", "name": "workspace-history", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/pending", "name": "workspace-pending", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/memory", "name": "workspace-memory", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/git", "name": "workspace-git", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/rag", "name": "workspace-rag", "mimeType": "application/json", "description": "RAG index summary"}),
    ];
    let out = out_dir();
    if out.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&out) {
            for entry in entries.flatten().take(40) {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name.starts_with('.') || name == "last-run.json" {
                    continue;
                }
                let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
                    "json" => "application/json",
                    "yaml" | "yml" => "application/yaml",
                    "txt" | "md" | "log" => "text/plain",
                    "html" => "text/html",
                    _ => "application/octet-stream",
                };
                resources.push(json!({
                    "uri": format!("pulse://out/{name}"),
                    "name": name,
                    "mimeType": mime
                }));
            }
        }
    }
    if let Ok(payload) = load_workspace(root) {
        for item in payload.collections.iter().take(50) {
            resources.push(json!({
                "uri": format!("pulse://workspace/request/{}", item.id),
                "name": item.name,
                "mimeType": "application/json"
            }));
        }
    }
    resources
}

pub(crate) fn read_workspace_resource(uri: &str) -> Result<Value, String> {
    if uri == "pulse://logs" {
        let contents = pulse_log::recent_json(Some(200));
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": serde_json::to_string_pretty(&contents).unwrap_or_default()
            }]
        }));
    }
    if uri == "pulse://last-run" {
        let contents = match load_last_run() {
            Some(value) => summarize_run_value(&value),
            None => return Err("No last run yet".into()),
        };
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": serde_json::to_string_pretty(&contents).unwrap_or_default()
            }]
        }));
    }
    if uri == "pulse://last-run/full" {
        let contents = match load_last_run() {
            Some(value) => value,
            None => return Err("No last run yet".into()),
        };
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": serde_json::to_string_pretty(&contents).unwrap_or_default()
            }]
        }));
    }
    if let Some(name) = uri.strip_prefix("pulse://out/") {
        let path = safe_out_file(name)?;
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
            "json" => "application/json",
            "yaml" | "yml" => "application/yaml",
            "txt" | "md" | "log" => "text/plain",
            "html" => "text/html",
            _ => "application/octet-stream",
        };
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": mime,
                "text": text
            }]
        }));
    }
    let root = workspace_root()?;
    let contents = if uri == "pulse://workspace/requests" {
        let payload = load_workspace(&root)?;
        serde_json::to_value(&payload.collections).unwrap_or(Value::Null)
    } else if uri == "pulse://workspace/environments" {
        let payload = load_workspace(&root)?;
        serde_json::to_value(&payload.environments).unwrap_or(Value::Null)
    } else if uri == "pulse://workspace/history" {
        let mut history = read_agent_history(&root)?;
        if history.len() > 50 {
            history = history.split_off(history.len() - 50);
        }
        Value::Array(history)
    } else if uri == "pulse://workspace/pending" {
        json!(list_pending(&root)?)
    } else if uri == "pulse://workspace/memory" {
        serde_json::to_value(list_facts(&root, None)?).unwrap_or(Value::Null)
    } else if uri == "pulse://workspace/git" {
        serde_json::to_value(git_status(&root)?).unwrap_or(Value::Null)
    } else if uri == "pulse://workspace/rag" {
        match pulse_core::load_rag_docs(&root) {
            Ok(docs) => json!({ "documents": docs.len() }),
            Err(error) => return Err(error),
        }
    } else if let Some(id) = uri.strip_prefix("pulse://workspace/request/") {
        let payload = load_workspace(&root)?;
        match find_saved(&payload, id) {
            Some(item) => serde_json::to_value(item).unwrap_or(Value::Null),
            None => return Err(format!("Resource not found: {uri}")),
        }
    } else {
        return Err(format!("Resource not found: {uri}"));
    };
    Ok(json!({
        "contents": [{
            "uri": uri,
            "mimeType": "application/json",
            "text": serde_json::to_string_pretty(&contents).unwrap_or_default()
        }]
    }))
}
