//! MCP resources for the Git workspace.
use crate::util::{find_saved, workspace_root};
use pulse_core::git_status;
use pulse_core::list_facts;
use pulse_core::workspace_fs::{list_pending, load_workspace, read_agent_history};
use serde_json::{json, Value};

pub(crate) fn workspace_resources(root: &str) -> Vec<Value> {
    let mut resources = vec![
        json!({"uri": "pulse://workspace/requests", "name": "workspace-requests", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/environments", "name": "workspace-environments", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/history", "name": "workspace-history", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/pending", "name": "workspace-pending", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/memory", "name": "workspace-memory", "mimeType": "application/json"}),
        json!({"uri": "pulse://workspace/git", "name": "workspace-git", "mimeType": "application/json"}),
    ];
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

