//! Postman / Bruno / Insomnia ↔ Pulse dump (import-focused parity with Python MCP).

use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn uid(prefix: &str) -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{prefix}_{ms}")
}

fn kv(key: &str, value: &str, enabled: bool) -> Value {
    json!({ "id": uid("kv"), "key": key, "value": value, "enabled": enabled })
}

fn parse_method(raw: &str) -> String {
    let method = raw.trim().to_uppercase();
    match method.as_str() {
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "QUERY" => method,
        _ => "GET".into(),
    }
}

pub fn detect_format(raw: &str) -> Option<&'static str> {
    if is_postman(raw) {
        Some("postman")
    } else if is_bruno(raw) {
        Some("bruno")
    } else if is_insomnia(raw) {
        Some("insomnia")
    } else {
        None
    }
}

pub fn is_postman(raw: &str) -> bool {
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    let collection = parsed.get("collection").unwrap_or(&parsed);
    collection
        .pointer("/info/schema")
        .and_then(|v| v.as_str())
        .is_some_and(|s| s.contains("postman"))
        || (collection.get("info").and_then(|i| i.get("name")).is_some()
            && collection.get("item").and_then(|v| v.as_array()).is_some())
}

pub fn is_bruno(raw: &str) -> bool {
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    parsed.get("bru").is_some()
        || parsed
            .get("items")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .any(|item| item.get("type").and_then(|v| v.as_str()) == Some("http"))
        || (parsed.get("name").is_some() && parsed.get("requests").is_some())
}

pub fn is_insomnia(raw: &str) -> bool {
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    parsed.get("__export_format").is_some()
        || parsed
            .get("resources")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .any(|item| {
                item.get("_type")
                    .and_then(|v| v.as_str())
                    .is_some_and(|t| t == "request" || t == "export")
            })
}

pub fn import_collection(raw: &str, format: &str) -> Result<Value, String> {
    match format {
        "postman" => import_postman(raw),
        "bruno" => import_bruno(raw),
        "insomnia" => import_insomnia(raw),
        "auto" => {
            let fmt = detect_format(raw).ok_or_else(|| {
                "Could not detect format; pass format=postman|bruno|insomnia".to_string()
            })?;
            import_collection(raw, fmt)
        }
        other => Err(format!("Unsupported format: {other}")),
    }
}

fn url_from_postman(url: &Value) -> String {
    if let Some(s) = url.as_str() {
        return s.to_string();
    }
    if let Some(raw) = url.get("raw").and_then(|v| v.as_str()) {
        return raw.to_string();
    }
    let host = url
        .get("host")
        .and_then(|v| v.as_array())
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p.as_str())
                .collect::<Vec<_>>()
                .join(".")
        })
        .unwrap_or_default();
    let path = url
        .get("path")
        .and_then(|v| v.as_array())
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p.as_str())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default();
    let protocol = url
        .get("protocol")
        .and_then(|v| v.as_str())
        .unwrap_or("https");
    if host.is_empty() {
        return String::new();
    }
    format!("{protocol}://{host}/{}", path.trim_start_matches('/'))
}

fn postman_headers(request: &Value) -> Vec<Value> {
    request
        .get("header")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .map(|item| {
            kv(
                item.get("key").and_then(|v| v.as_str()).unwrap_or(""),
                item.get("value").and_then(|v| v.as_str()).unwrap_or(""),
                item.get("disabled") != Some(&Value::Bool(true)),
            )
        })
        .collect()
}

fn postman_query(url: &Value) -> Vec<Value> {
    url.get("query")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .map(|item| {
            kv(
                item.get("key").and_then(|v| v.as_str()).unwrap_or(""),
                item.get("value").and_then(|v| v.as_str()).unwrap_or(""),
                item.get("disabled") != Some(&Value::Bool(true)),
            )
        })
        .collect()
}

fn walk_postman_items(
    items: &[Value],
    collection_id: &str,
    folder: &str,
    out: &mut Vec<Value>,
    folders: &mut Vec<String>,
) {
    for item in items {
        if let Some(children) = item.get("item").and_then(|v| v.as_array()) {
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("folder");
            let next = if folder.is_empty() {
                name.to_string()
            } else {
                format!("{folder}/{name}")
            };
            if !folders.contains(&next) {
                folders.push(next.clone());
            }
            walk_postman_items(children, collection_id, &next, out, folders);
            continue;
        }
        let Some(request) = item.get("request") else {
            continue;
        };
        let method = parse_method(request.get("method").and_then(|v| v.as_str()).unwrap_or("GET"));
        let url_val = request.get("url").cloned().unwrap_or(Value::Null);
        let url = url_from_postman(&url_val);
        if url.is_empty() {
            continue;
        }
        let body_obj = request.get("body").cloned().unwrap_or(Value::Null);
        let mode = body_obj.get("mode").and_then(|v| v.as_str()).unwrap_or("");
        let (body_kind, body, form) = match mode {
            "raw" => {
                let language = body_obj
                    .pointer("/options/raw/language")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let text = body_obj.get("raw").and_then(|v| v.as_str()).unwrap_or("");
                if language == "json" || text.trim_start().starts_with('{') {
                    ("json", text.to_string(), Vec::new())
                } else {
                    ("raw", text.to_string(), Vec::new())
                }
            }
            "urlencoded" => {
                let form: Vec<Value> = body_obj
                    .get("urlencoded")
                    .and_then(|v| v.as_array())
                    .into_iter()
                    .flatten()
                    .map(|item| {
                        kv(
                            item.get("key").and_then(|v| v.as_str()).unwrap_or(""),
                            item.get("value").and_then(|v| v.as_str()).unwrap_or(""),
                            item.get("disabled") != Some(&Value::Bool(true)),
                        )
                    })
                    .collect();
                ("form", String::new(), form)
            }
            _ => ("none", String::new(), Vec::new()),
        };
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Request")
            .to_string();
        let api = json!({
            "id": uid("req"),
            "name": name,
            "protocol": "http",
            "method": method,
            "url": url,
            "headers": postman_headers(request),
            "query": postman_query(&url_val),
            "pathParams": [],
            "bodyKind": body_kind,
            "body": body,
            "form": form,
            "multipart": [],
            "auth": { "authType": "inherit" },
            "tests": "",
            "preRequestScript": ""
        });
        let mut saved = json!({
            "id": uid("saved"),
            "name": name,
            "collectionId": collection_id,
            "request": api
        });
        if !folder.is_empty() {
            saved["folder"] = json!(folder);
        }
        out.push(saved);
    }
}

pub fn import_postman(raw: &str) -> Result<Value, String> {
    let parsed: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let collection = parsed.get("collection").unwrap_or(&parsed);
    let items = collection
        .get("item")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Postman collection has no requests.".to_string())?;
    let collection_id = uid("col");
    let mut requests = Vec::new();
    let mut folders = Vec::new();
    walk_postman_items(items, &collection_id, "", &mut requests, &mut folders);
    if requests.is_empty() {
        return Err("No valid requests found in Postman collection.".into());
    }
    let name = collection
        .pointer("/info/name")
        .and_then(|v| v.as_str())
        .unwrap_or("Imported Collection");
    Ok(json!({
        "version": 1,
        "collectionGroups": [{
            "id": collection_id,
            "name": name,
            "source": "postman",
            "folders": folders
        }],
        "collections": requests
    }))
}

pub fn import_bruno(raw: &str) -> Result<Value, String> {
    let parsed: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let collection_id = uid("col");
    let name = parsed
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Bruno import");
    let items = parsed
        .get("items")
        .or_else(|| parsed.get("requests"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut requests = Vec::new();
    for item in items {
        let typ = item.get("type").and_then(|v| v.as_str()).unwrap_or("http");
        if typ != "http" && item.get("request").is_none() && item.get("url").is_none() {
            continue;
        }
        let request = item.get("request").cloned().unwrap_or(item.clone());
        let method = parse_method(
            request
                .get("method")
                .and_then(|v| v.as_str())
                .unwrap_or("GET"),
        );
        let url = request
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if url.is_empty() {
            continue;
        }
        let req_name = item
            .get("name")
            .or_else(|| request.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("Request");
        let api = json!({
            "id": uid("req"),
            "name": req_name,
            "protocol": "http",
            "method": method,
            "url": url,
            "headers": [],
            "query": [],
            "pathParams": [],
            "bodyKind": "none",
            "body": "",
            "form": [],
            "multipart": [],
            "auth": { "authType": "inherit" },
            "tests": "",
            "preRequestScript": ""
        });
        requests.push(json!({
            "id": uid("saved"),
            "name": req_name,
            "collectionId": collection_id,
            "request": api
        }));
    }
    if requests.is_empty() {
        return Err("No HTTP requests found in Bruno collection.".into());
    }
    Ok(json!({
        "version": 1,
        "collectionGroups": [{
            "id": collection_id,
            "name": name,
            "source": "bruno",
            "folders": []
        }],
        "collections": requests
    }))
}

pub fn import_insomnia(raw: &str) -> Result<Value, String> {
    let parsed: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let collection_id = uid("col");
    let resources = parsed
        .get("resources")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let name = resources
        .iter()
        .find(|item| item.get("_type").and_then(|v| v.as_str()) == Some("workspace"))
        .and_then(|item| item.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("Insomnia import")
        .to_string();
    let mut requests = Vec::new();
    for item in resources {
        if item.get("_type").and_then(|v| v.as_str()) != Some("request") {
            continue;
        }
        let method = parse_method(item.get("method").and_then(|v| v.as_str()).unwrap_or("GET"));
        let url = item
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if url.is_empty() {
            continue;
        }
        let req_name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Request");
        let api = json!({
            "id": uid("req"),
            "name": req_name,
            "protocol": "http",
            "method": method,
            "url": url,
            "headers": [],
            "query": [],
            "pathParams": [],
            "bodyKind": "none",
            "body": "",
            "form": [],
            "multipart": [],
            "auth": { "authType": "inherit" },
            "tests": "",
            "preRequestScript": ""
        });
        requests.push(json!({
            "id": uid("saved"),
            "name": req_name,
            "collectionId": collection_id,
            "request": api
        }));
    }
    if requests.is_empty() {
        return Err("No requests found in Insomnia export.".into());
    }
    Ok(json!({
        "version": 1,
        "collectionGroups": [{
            "id": collection_id,
            "name": name,
            "source": "insomnia",
            "folders": []
        }],
        "collections": requests
    }))
}

/// Export first collection group as Postman v2.1 JSON text.
pub fn export_postman(payload: &Value) -> Result<String, String> {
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
        .cloned()
        .unwrap_or_default();
    let items: Vec<Value> = requests
        .iter()
        .filter(|item| {
            item.get("collectionId")
                .and_then(|v| v.as_str())
                .map(|id| id.is_empty() || id == group_id)
                .unwrap_or(true)
        })
        .map(|saved| {
            let request = saved.get("request").cloned().unwrap_or(Value::Null);
            json!({
                "name": saved.get("name").cloned().unwrap_or(json!("Request")),
                "request": {
                    "method": request.get("method").cloned().unwrap_or(json!("GET")),
                    "header": request.get("headers").cloned().unwrap_or(json!([])),
                    "url": request.get("url").cloned().unwrap_or(json!("")),
                    "body": {
                        "mode": "raw",
                        "raw": request.get("body").cloned().unwrap_or(json!(""))
                    }
                }
            })
        })
        .collect();
    let exported = json!({
        "info": {
            "name": group.get("name").cloned().unwrap_or(json!("Pulse")),
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": items
    });
    serde_json::to_string_pretty(&exported).map_err(|e| e.to_string())
}

pub fn export_collection(payload: &Value, format: &str) -> Result<String, String> {
    match format {
        "postman" => export_postman(payload),
        "bruno" => {
            let groups = payload
                .get("collectionGroups")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "Pulse dump needs collectionGroups".to_string())?;
            let group = groups.first().ok_or_else(|| "Pulse dump needs collectionGroups".to_string())?;
            let group_id = group.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let requests: Vec<Value> = payload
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
                .map(|saved| {
                    let request = saved.get("request").cloned().unwrap_or(Value::Null);
                    json!({
                        "type": "http",
                        "name": saved.get("name"),
                        "request": {
                            "method": request.get("method"),
                            "url": request.get("url"),
                        }
                    })
                })
                .collect();
            serde_json::to_string_pretty(&json!({
                "name": group.get("name"),
                "items": requests
            }))
            .map_err(|e| e.to_string())
        }
        "insomnia" => {
            let groups = payload
                .get("collectionGroups")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "Pulse dump needs collectionGroups".to_string())?;
            let group = groups.first().ok_or_else(|| "Pulse dump needs collectionGroups".to_string())?;
            let group_id = group.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let mut resources = vec![json!({
                "_type": "workspace",
                "_id": "wrk_pulse",
                "name": group.get("name")
            })];
            for saved in payload
                .get("collections")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
            {
                if let Some(id) = saved.get("collectionId").and_then(|v| v.as_str()) {
                    if !id.is_empty() && id != group_id {
                        continue;
                    }
                }
                let request = saved.get("request").cloned().unwrap_or(Value::Null);
                resources.push(json!({
                    "_type": "request",
                    "_id": saved.get("id"),
                    "parentId": "wrk_pulse",
                    "name": saved.get("name"),
                    "method": request.get("method"),
                    "url": request.get("url"),
                }));
            }
            serde_json::to_string_pretty(&json!({
                "__export_format": 4,
                "__export_source": "pulse",
                "resources": resources
            }))
            .map_err(|e| e.to_string())
        }
        other => Err(format!("format must be postman|bruno|insomnia, got {other}")),
    }
}
