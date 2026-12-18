//! Shared helpers for collection import/export.

use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static UID_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn uid(prefix: &str) -> String {
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = UID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{ns}_{seq}")
}

pub(super) fn kv(key: &str, value: &str, enabled: bool) -> Value {
    json!({ "id": uid("kv"), "key": key, "value": value, "enabled": enabled })
}

pub(super) fn parse_method(raw: &str) -> String {
    let method = raw.trim().to_uppercase();
    match method.as_str() {
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "QUERY" => method,
        _ => "GET".into(),
    }
}

pub(super) fn parse_headers(rows: Option<&Value>) -> Vec<Value> {
    rows.and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .map(|item| {
            kv(
                item.get("key")
                    .or_else(|| item.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(""),
                item.get("value").and_then(|v| v.as_str()).unwrap_or(""),
                item.get("disabled") != Some(&Value::Bool(true))
                    && item.get("enabled") != Some(&Value::Bool(false)),
            )
        })
        .collect()
}

pub(super) fn parse_query(rows: Option<&Value>) -> Vec<Value> {
    parse_headers(rows)
}

pub(super) fn body_from_request(request: &Value) -> (&'static str, String, Vec<Value>) {
    // Covers common Bruno/Insomnia/Postman-ish shapes.
    if let Some(graphql) = request.get("graphql") {
        let query = graphql
            .get("query")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !query.is_empty() {
            return ("graphql", query, Vec::new());
        }
    }
    if let Some(raw) = request
        .get("body")
        .and_then(|b| b.get("text").or_else(|| b.get("raw")))
        .and_then(|v| v.as_str())
    {
        let mode = request
            .get("body")
            .and_then(|b| b.get("mode"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if mode == "json" || raw.trim_start().starts_with('{') || raw.trim_start().starts_with('[') {
            return ("json", raw.to_string(), Vec::new());
        }
        return ("raw", raw.to_string(), Vec::new());
    }
    if let Some(raw) = request.get("body").and_then(|v| v.as_str()) {
        if raw.trim_start().starts_with('{') || raw.trim_start().starts_with('[') {
            return ("json", raw.to_string(), Vec::new());
        }
        return ("raw", raw.to_string(), Vec::new());
    }
    if let Some(form) = request
        .get("body")
        .and_then(|b| b.get("form").or_else(|| b.get("params")))
        .and_then(|v| v.as_array())
    {
        let form = form
            .iter()
            .map(|item| {
                kv(
                    item.get("key")
                        .or_else(|| item.get("name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                    item.get("value").and_then(|v| v.as_str()).unwrap_or(""),
                    item.get("disabled") != Some(&Value::Bool(true))
                        && item.get("enabled") != Some(&Value::Bool(false)),
                )
            })
            .collect();
        return ("form", String::new(), form);
    }
    ("none", String::new(), Vec::new())
}

pub(super) fn str_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

pub(super) fn export_kv_rows(rows: Option<&Value>) -> Vec<Value> {
    rows.and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let key = item
                .get("key")
                .or_else(|| item.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let value = item.get("value").and_then(|v| v.as_str()).unwrap_or("");
            if key.trim().is_empty() && value.trim().is_empty() {
                return None;
            }
            let mut row = json!({ "key": key, "value": value });
            if item.get("enabled") == Some(&Value::Bool(false)) {
                row["disabled"] = json!(true);
            }
            Some(row)
        })
        .collect()
}

pub(super) fn group_requests_for_export<'a>(
    requests: &'a [Value],
    folders: &[String],
) -> (Vec<&'a Value>, Vec<(String, Vec<&'a Value>)>) {
    let mut root = Vec::new();
    let mut by_folder: Vec<(String, Vec<&Value>)> = folders
        .iter()
        .map(|folder| (folder.clone(), Vec::new()))
        .collect();
    for saved in requests {
        let folder = saved.get("folder").and_then(|v| v.as_str()).unwrap_or("");
        if folder.is_empty() {
            root.push(saved);
            continue;
        }
        if let Some((_, bucket)) = by_folder.iter_mut().find(|(name, _)| name == folder) {
            bucket.push(saved);
        } else {
            by_folder.push((folder.to_string(), vec![saved]));
        }
    }
    (root, by_folder)
}

pub(super) fn first_group_and_requests(payload: &Value) -> Result<(&Value, Vec<&Value>), String> {
    let groups = payload
        .get("collectionGroups")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Pulse dump needs collectionGroups".to_string())?;
    let group = groups
        .first()
        .ok_or_else(|| "Pulse dump needs collectionGroups".to_string())?;
    let group_id = group.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let requests = payload
        .get("collections")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter(|item| {
            item.get("collectionId")
                .and_then(|v| v.as_str())
                .map(|id| id.is_empty() || id == group_id)
                .unwrap_or(true)
        })
        .collect();
    Ok((group, requests))
}
