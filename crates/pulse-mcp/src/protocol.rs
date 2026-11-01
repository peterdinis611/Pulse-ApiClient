//! MCP JSON-RPC methods other than tools/call.
use crate::prompts::{get_prompt, list_prompts};
use crate::resources::{read_workspace_resource, workspace_resources};
use crate::tools::tools;
use crate::util::{workspace_root, VERSION};
use serde_json::{json, Value};

pub(crate) fn handle(message: &Value) -> Option<Value> {
    let method = message.get("method")?.as_str()?;
    let id = message.get("id").cloned();
    if method == "notifications/initialized" || method == "notifications/cancelled" {
        return None;
    }
    if method == "initialize" {
        return Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": { "name": "pulse", "version": VERSION }
            }
        }));
    }
    if method == "ping" {
        return Some(json!({ "jsonrpc": "2.0", "id": id, "result": {} }));
    }
    if method == "tools/list" {
        return Some(json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": tools() } }));
    }
    if method == "prompts/list" {
        return Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "prompts": list_prompts() }
        }));
    }
    if method == "prompts/get" {
        let name = message
            .pointer("/params/name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let arguments = message
            .pointer("/params/arguments")
            .cloned()
            .unwrap_or(json!({}));
        return Some(match get_prompt(name, &arguments) {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32602, "message": error }
            }),
        });
    }
    if method == "resources/list" {
        let resources = workspace_root()
            .map(|root| workspace_resources(&root))
            .unwrap_or_default();
        return Some(json!({ "jsonrpc": "2.0", "id": id, "result": { "resources": resources } }));
    }
    if method == "resources/templates/list" {
        return Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "resourceTemplates": [{
                    "uriTemplate": "pulse://workspace/request/{id}",
                    "name": "Workspace request",
                    "mimeType": "application/json"
                }]
            }
        }));
    }
    if method == "resources/read" {
        let uri = message
            .pointer("/params/uri")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        return Some(match read_workspace_resource(uri) {
            Ok(contents) => json!({ "jsonrpc": "2.0", "id": id, "result": contents }),
            Err(error) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32002, "message": error }
            }),
        });
    }
    None
}
