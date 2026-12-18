//! Postman v2.x import/export.

use serde_json::{json, Value};

use super::common::{
    export_kv_rows, first_group_and_requests, group_requests_for_export, kv, parse_method,
    str_field, uid,
};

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

fn export_auth(auth: Option<&Value>) -> Option<Value> {
    let auth = auth?;
    let auth_type = auth.get("authType").and_then(|v| v.as_str()).unwrap_or("none");
    match auth_type {
        "inherit" => Some(json!({ "type": "inherit" })),
        "bearer" => Some(json!({
            "type": "bearer",
            "bearer": [{ "key": "token", "value": str_field(auth, "bearerToken"), "type": "string" }]
        })),
        "basic" => Some(json!({
            "type": "basic",
            "basic": [
                { "key": "username", "value": str_field(auth, "basicUsername"), "type": "string" },
                { "key": "password", "value": str_field(auth, "basicPassword"), "type": "string" }
            ]
        })),
        "apiKey" => {
            let api_key_in = str_field(auth, "apiKeyIn");
            Some(json!({
                "type": "apikey",
                "apikey": [
                    { "key": "key", "value": str_field(auth, "apiKeyKey"), "type": "string" },
                    { "key": "value", "value": str_field(auth, "apiKeyValue"), "type": "string" },
                    { "key": "in", "value": if api_key_in.is_empty() { "header".into() } else { api_key_in }, "type": "string" }
                ]
            }))
        }
        "none" | "" => None,
        _ => None,
    }
}

fn export_events(pre: &str, tests: &str) -> Option<Value> {
    let mut events = Vec::new();
    if !pre.trim().is_empty() {
        events.push(json!({
            "listen": "prerequest",
            "script": {
                "type": "text/javascript",
                "exec": pre.split('\n').collect::<Vec<_>>()
            }
        }));
    }
    if !tests.trim().is_empty() {
        events.push(json!({
            "listen": "test",
            "script": {
                "type": "text/javascript",
                "exec": tests.split('\n').collect::<Vec<_>>()
            }
        }));
    }
    if events.is_empty() {
        None
    } else {
        Some(Value::Array(events))
    }
}

fn export_postman_body(request: &Value) -> Option<Value> {
    let kind = request.get("bodyKind").and_then(|v| v.as_str()).unwrap_or("none");
    match kind {
        "none" => None,
        "graphql" => Some(json!({
            "mode": "graphql",
            "graphql": {
                "query": str_field(request, "graphqlQuery"),
                "variables": str_field(request, "graphqlVariables")
            }
        })),
        "form" => Some(json!({
            "mode": "urlencoded",
            "urlencoded": export_kv_rows(request.get("form"))
        })),
        "multipart" => {
            let formdata: Vec<Value> = request
                .get("multipart")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|field| {
                    let is_file = field.get("fieldType").and_then(|v| v.as_str()) == Some("file");
                    let mut row = json!({
                        "key": str_field(field, "key"),
                        "value": if is_file { str_field(field, "fileName") } else { str_field(field, "value") },
                        "type": if is_file { "file" } else { "text" }
                    });
                    if field.get("enabled") == Some(&Value::Bool(false)) {
                        row["disabled"] = json!(true);
                    }
                    row
                })
                .collect();
            Some(json!({ "mode": "formdata", "formdata": formdata }))
        }
        "json" => Some(json!({
            "mode": "raw",
            "raw": str_field(request, "body"),
            "options": { "raw": { "language": "json" } }
        })),
        _ => Some(json!({ "mode": "raw", "raw": str_field(request, "body") })),
    }
}

fn export_postman_request(saved: &Value) -> Value {
    let request = saved.get("request").cloned().unwrap_or(Value::Null);
    let query = export_kv_rows(request.get("query"));
    let path_params = export_kv_rows(request.get("pathParams"));
    let url_raw = str_field(&request, "url");
    let url = if query.is_empty() && path_params.is_empty() {
        json!(url_raw)
    } else {
        let mut url = json!({ "raw": url_raw });
        if !query.is_empty() {
            url["query"] = json!(query);
        }
        if !path_params.is_empty() {
            url["variable"] = json!(path_params);
        }
        url
    };
    let method = if request.get("bodyKind").and_then(|v| v.as_str()) == Some("graphql") {
        "POST".to_string()
    } else {
        str_field(&request, "method")
    };
    let mut postman_request = json!({
        "method": if method.is_empty() { "GET".into() } else { method },
        "header": export_kv_rows(request.get("headers")),
        "url": url
    });
    if let Some(body) = export_postman_body(&request) {
        postman_request["body"] = body;
    }
    if let Some(auth) = export_auth(request.get("auth")) {
        postman_request["auth"] = auth;
    }
    let mut item = json!({
        "name": saved.get("name").cloned().unwrap_or_else(|| json!(str_field(&request, "name"))),
        "request": postman_request
    });
    if let Some(events) = export_events(
        &str_field(&request, "preRequestScript"),
        &str_field(&request, "tests"),
    ) {
        item["event"] = events;
    }
    item
}

/// Export first collection group as Postman v2.1 JSON text.
pub fn export_postman(payload: &Value) -> Result<String, String> {
    let (group, requests) = first_group_and_requests(payload)?;
    let folders: Vec<String> = group
        .get("folders")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let owned: Vec<Value> = requests.into_iter().cloned().collect();
    let (root, by_folder) = group_requests_for_export(&owned, &folders);
    let mut items: Vec<Value> = root.iter().map(|saved| export_postman_request(saved)).collect();
    for (folder, folder_requests) in by_folder {
        let name = folder.rsplit('/').next().unwrap_or(&folder);
        items.push(json!({
            "name": name,
            "item": folder_requests.iter().map(|saved| export_postman_request(saved)).collect::<Vec<_>>()
        }));
    }
    let mut exported = json!({
        "info": {
            "name": group.get("name").cloned().unwrap_or(json!("Pulse")),
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": items
    });
    if let Some(auth) = export_auth(group.get("auth")) {
        exported["auth"] = auth;
    }
    let variables = export_kv_rows(group.get("variables"));
    if !variables.is_empty() {
        exported["variable"] = json!(variables);
    }
    if let Some(events) = export_events(
        &str_field(group, "preRequestScript"),
        &str_field(group, "tests"),
    ) {
        exported["event"] = events;
    }
    serde_json::to_string_pretty(&exported).map_err(|e| e.to_string())
}
