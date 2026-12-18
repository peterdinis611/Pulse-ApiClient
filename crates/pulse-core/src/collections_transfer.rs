//! Postman / Bruno / Insomnia ↔ Pulse dump (import-focused parity with Python MCP).

use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static UID_COUNTER: AtomicU64 = AtomicU64::new(0);

fn uid(prefix: &str) -> String {
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = UID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{ns}_{seq}")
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

fn parse_headers(rows: Option<&Value>) -> Vec<Value> {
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

fn parse_query(rows: Option<&Value>) -> Vec<Value> {
    parse_headers(rows)
}

fn body_from_request(request: &Value) -> (&'static str, String, Vec<Value>) {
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
        let headers = parse_headers(request.get("headers"));
        let query = parse_query(request.get("query").or_else(|| request.get("params")));
        let (body_kind, body, form) = body_from_request(&request);
        let tests = request
            .get("tests")
            .or_else(|| request.get("testScript"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let pre_request = request
            .get("preRequestScript")
            .or_else(|| request.get("preRequest"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let api = json!({
            "id": uid("req"),
            "name": req_name,
            "protocol": "http",
            "method": method,
            "url": url,
            "headers": headers,
            "query": query,
            "pathParams": [],
            "bodyKind": body_kind,
            "body": body,
            "form": form,
            "multipart": [],
            "auth": { "authType": "inherit" },
            "tests": tests,
            "preRequestScript": pre_request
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
        let headers = parse_headers(item.get("headers"));
        let query = parse_query(item.get("parameters"));
        let (body_kind, body, form) = body_from_request(&item);
        let api = json!({
            "id": uid("req"),
            "name": req_name,
            "protocol": "http",
            "method": method,
            "url": url,
            "headers": headers,
            "query": query,
            "pathParams": [],
            "bodyKind": body_kind,
            "body": body,
            "form": form,
            "multipart": [],
            "auth": { "authType": "inherit" },
            "tests": item.get("tests").and_then(|v| v.as_str()).unwrap_or(""),
            "preRequestScript": item.get("preRequestScript").and_then(|v| v.as_str()).unwrap_or("")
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

fn str_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn export_kv_rows(rows: Option<&Value>) -> Vec<Value> {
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

fn group_requests_for_export<'a>(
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

fn first_group_and_requests(payload: &Value) -> Result<(&Value, Vec<&Value>), String> {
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

fn export_bruno_kv(rows: Option<&Value>) -> Vec<Value> {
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
            Some(json!({
                "name": key,
                "value": value,
                "enabled": item.get("enabled") != Some(&Value::Bool(false))
            }))
        })
        .collect()
}

fn export_bruno_auth(auth: Option<&Value>) -> Value {
    let Some(auth) = auth else {
        return json!({ "mode": "none" });
    };
    match auth.get("authType").and_then(|v| v.as_str()).unwrap_or("none") {
        "bearer" => json!({ "mode": "bearer", "bearer": { "token": str_field(auth, "bearerToken") } }),
        "basic" => json!({
            "mode": "basic",
            "basic": {
                "username": str_field(auth, "basicUsername"),
                "password": str_field(auth, "basicPassword")
            }
        }),
        "apiKey" => json!({
            "mode": "apikey",
            "apikey": {
                "key": str_field(auth, "apiKeyKey"),
                "value": str_field(auth, "apiKeyValue"),
                "placement": if str_field(auth, "apiKeyIn") == "query" { "query" } else { "header" }
            }
        }),
        _ => json!({ "mode": "none" }),
    }
}

fn export_bruno_body(request: &Value) -> Value {
    match request.get("bodyKind").and_then(|v| v.as_str()).unwrap_or("none") {
        "json" => json!({ "mode": "json", "json": str_field(request, "body") }),
        "raw" => json!({ "mode": "text", "text": str_field(request, "body") }),
        "form" => json!({ "mode": "formUrlEncoded", "formUrlEncoded": export_bruno_kv(request.get("form")) }),
        "multipart" => {
            let rows: Vec<Value> = request
                .get("multipart")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|field| {
                    let is_file = field.get("fieldType").and_then(|v| v.as_str()) == Some("file");
                    json!({
                        "name": str_field(field, "key"),
                        "value": if is_file { str_field(field, "fileName") } else { str_field(field, "value") },
                        "enabled": field.get("enabled") != Some(&Value::Bool(false)),
                        "type": if is_file { "file" } else { "text" }
                    })
                })
                .collect();
            json!({ "mode": "multipartForm", "multipartForm": rows })
        }
        "graphql" => json!({
            "mode": "graphql",
            "graphql": {
                "query": str_field(request, "graphqlQuery"),
                "variables": str_field(request, "graphqlVariables")
            }
        }),
        _ => json!({ "mode": "none" }),
    }
}

fn export_bruno_request(saved: &Value) -> Value {
    let request = saved.get("request").cloned().unwrap_or(Value::Null);
    let is_graphql = request.get("bodyKind").and_then(|v| v.as_str()) == Some("graphql");
    let mut params = export_bruno_kv(request.get("query"));
    for mut row in export_bruno_kv(request.get("pathParams")) {
        row["type"] = json!("path");
        params.push(row);
    }
    for row in params.iter_mut() {
        if row.get("type").is_none() {
            row["type"] = json!("query");
        }
    }
    json!({
        "type": if is_graphql { "graphql" } else { "http" },
        "name": saved.get("name").cloned().unwrap_or_else(|| json!("Request")),
        "request": {
            "url": str_field(&request, "url"),
            "method": if is_graphql { "POST".into() } else if str_field(&request, "method").is_empty() { "GET".into() } else { str_field(&request, "method") },
            "headers": export_bruno_kv(request.get("headers")),
            "params": params,
            "body": export_bruno_body(&request),
            "auth": export_bruno_auth(request.get("auth")),
            "script": {
                "req": str_field(&request, "preRequestScript"),
                "res": str_field(&request, "tests")
            }
        }
    })
}

fn export_insomnia_auth(auth: Option<&Value>) -> Value {
    let Some(auth) = auth else {
        return json!({});
    };
    match auth.get("authType").and_then(|v| v.as_str()).unwrap_or("none") {
        "bearer" => json!({ "type": "bearer", "token": str_field(auth, "bearerToken") }),
        "basic" => json!({
            "type": "basic",
            "username": str_field(auth, "basicUsername"),
            "password": str_field(auth, "basicPassword")
        }),
        "apiKey" => json!({
            "type": "apikey",
            "key": str_field(auth, "apiKeyKey"),
            "value": str_field(auth, "apiKeyValue"),
            "addTo": if str_field(auth, "apiKeyIn") == "query" { "queryParams" } else { "header" }
        }),
        _ => json!({}),
    }
}

fn export_insomnia_body(request: &Value) -> Value {
    match request.get("bodyKind").and_then(|v| v.as_str()).unwrap_or("none") {
        "json" => json!({ "mimeType": "application/json", "text": str_field(request, "body") }),
        "raw" => json!({ "mimeType": "text/plain", "text": str_field(request, "body") }),
        "form" => json!({
            "mimeType": "application/x-www-form-urlencoded",
            "params": export_kv_rows(request.get("form")).into_iter().map(|row| {
                json!({ "name": row.get("key").cloned().unwrap_or(json!("")), "value": row.get("value").cloned().unwrap_or(json!("")), "disabled": row.get("disabled").cloned().unwrap_or(json!(false)) })
            }).collect::<Vec<_>>()
        }),
        "multipart" => {
            let params: Vec<Value> = request
                .get("multipart")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .map(|field| {
                    let is_file = field.get("fieldType").and_then(|v| v.as_str()) == Some("file");
                    let value = if is_file {
                        String::new()
                    } else {
                        str_field(field, "value")
                    };
                    let mut row = json!({
                        "name": str_field(field, "key"),
                        "value": value
                    });
                    if field.get("enabled") == Some(&Value::Bool(false)) {
                        row["disabled"] = json!(true);
                    }
                    if is_file {
                        row["type"] = json!("file");
                        row["fileName"] = json!(str_field(field, "fileName"));
                    }
                    row
                })
                .collect();
            json!({ "mimeType": "multipart/form-data", "params": params })
        }
        "graphql" => {
            let vars = serde_json::from_str::<Value>(&str_field(request, "graphqlVariables"))
                .unwrap_or_else(|_| json!({}));
            json!({
                "mimeType": "application/graphql",
                "text": serde_json::to_string(&json!({
                    "query": str_field(request, "graphqlQuery"),
                    "variables": vars
                })).unwrap_or_default()
            })
        }
        _ => json!({}),
    }
}

fn ensure_insomnia_folder(
    path: &str,
    workspace_id: &str,
    folder_ids: &mut std::collections::HashMap<String, String>,
    resources: &mut Vec<Value>,
    sort_key: &mut i64,
) -> String {
    let path = path.trim_matches(|c| c == '/' || c == ' ');
    if path.is_empty() {
        return workspace_id.to_string();
    }
    if let Some(id) = folder_ids.get(path) {
        return id.clone();
    }
    let parts: Vec<&str> = path.split('/').collect();
    let mut parent = workspace_id.to_string();
    let mut built = String::new();
    for part in parts {
        if !built.is_empty() {
            built.push('/');
        }
        built.push_str(part);
        if let Some(id) = folder_ids.get(&built) {
            parent = id.clone();
            continue;
        }
        let folder_id = uid("fld");
        *sort_key += 1;
        resources.push(json!({
            "_id": folder_id,
            "_type": "request_group",
            "parentId": parent,
            "name": part,
            "metaSortKey": *sort_key
        }));
        folder_ids.insert(built.clone(), folder_id.clone());
        parent = folder_id;
    }
    parent
}

pub fn export_collection(payload: &Value, format: &str) -> Result<String, String> {
    match format {
        "postman" => export_postman(payload),
        "bruno" => {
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
            let mut items: Vec<Value> = root.iter().map(|saved| export_bruno_request(saved)).collect();
            for (folder, folder_requests) in by_folder {
                let name = folder.rsplit('/').next().unwrap_or(&folder);
                items.push(json!({
                    "type": "folder",
                    "name": name,
                    "items": folder_requests.iter().map(|saved| export_bruno_request(saved)).collect::<Vec<_>>()
                }));
            }
            serde_json::to_string_pretty(&json!({
                "name": group.get("name").cloned().unwrap_or(json!("Collection")),
                "version": "1",
                "items": items
            }))
            .map_err(|e| e.to_string())
        }
        "insomnia" => {
            let (group, requests) = first_group_and_requests(payload)?;
            let workspace_id = uid("wrk");
            let mut resources = vec![json!({
                "_id": workspace_id,
                "_type": "workspace",
                "parentId": Value::Null,
                "name": group.get("name").cloned().unwrap_or(json!("Collection")),
                "scope": "collection"
            })];
            let mut folder_ids: std::collections::HashMap<String, String> =
                std::collections::HashMap::new();
            let mut sort_key = 0i64;
            for path in group
                .get("folders")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
            {
                let _ = ensure_insomnia_folder(
                    path,
                    &workspace_id,
                    &mut folder_ids,
                    &mut resources,
                    &mut sort_key,
                );
            }
            for saved in requests {
                let request = saved.get("request").cloned().unwrap_or(Value::Null);
                let folder = saved.get("folder").and_then(|v| v.as_str()).unwrap_or("");
                let parent_id = ensure_insomnia_folder(
                    folder,
                    &workspace_id,
                    &mut folder_ids,
                    &mut resources,
                    &mut sort_key,
                );
                let is_graphql = request.get("bodyKind").and_then(|v| v.as_str()) == Some("graphql");
                let method = if is_graphql {
                    "POST".to_string()
                } else {
                    let method = str_field(&request, "method");
                    if method.is_empty() {
                        "GET".into()
                    } else {
                        method
                    }
                };
                sort_key += 1;
                resources.push(json!({
                    "_id": saved.get("id").cloned().unwrap_or_else(|| json!(uid("req"))),
                    "_type": "request",
                    "parentId": parent_id,
                    "name": saved.get("name").cloned().unwrap_or(json!("Request")),
                    "method": method,
                    "url": str_field(&request, "url"),
                    "headers": export_kv_rows(request.get("headers")).into_iter().map(|row| {
                        json!({
                            "name": row.get("key").cloned().unwrap_or(json!("")),
                            "value": row.get("value").cloned().unwrap_or(json!("")),
                            "disabled": row.get("disabled").cloned().unwrap_or(json!(false))
                        })
                    }).collect::<Vec<_>>(),
                    "parameters": export_kv_rows(request.get("query")).into_iter().map(|row| {
                        json!({
                            "name": row.get("key").cloned().unwrap_or(json!("")),
                            "value": row.get("value").cloned().unwrap_or(json!("")),
                            "disabled": row.get("disabled").cloned().unwrap_or(json!(false))
                        })
                    }).collect::<Vec<_>>(),
                    "body": export_insomnia_body(&request),
                    "authentication": export_insomnia_auth(request.get("auth")),
                    "metaSortKey": sort_key
                }));
            }
            serde_json::to_string_pretty(&json!({
                "_type": "export",
                "__export_format": 4,
                "__export_source": "pulse.export",
                "resources": resources
            }))
            .map_err(|e| e.to_string())
        }
        other => Err(format!("format must be postman|bruno|insomnia, got {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn uid_is_unique_for_batch() {
        let mut ids = HashSet::new();
        for _ in 0..5_000 {
            let id = uid("req");
            assert!(ids.insert(id), "duplicate uid generated");
        }
    }

    #[test]
    fn import_bruno_maps_common_http_fields() {
        let raw = r#"{
            "name":"suite",
            "items":[{"type":"http","name":"A","request":{
                "method":"POST",
                "url":"https://api.example.com/items",
                "headers":[{"key":"x-token","value":"abc"}],
                "query":[{"key":"q","value":"1"}],
                "body":{"text":"{\"ok\":true}","mode":"json"},
                "tests":"expect(true).toBe(true)"
            }}]
        }"#;
        let imported = import_bruno(raw).expect("import");
        let req = &imported["collections"][0]["request"];
        assert_eq!(req["method"], "POST");
        assert_eq!(req["bodyKind"], "json");
        assert_eq!(req["headers"][0]["key"], "x-token");
        assert_eq!(req["query"][0]["key"], "q");
    }

    #[test]
    fn export_postman_keeps_auth_body_and_scripts() {
        let payload = json!({
            "collectionGroups": [{ "id": "col_1", "name": "Suite", "folders": ["auth"] }],
            "collections": [{
                "id": "saved_1",
                "name": "Create",
                "collectionId": "col_1",
                "folder": "auth",
                "request": {
                    "method": "POST",
                    "url": "https://api.example.com/items",
                    "headers": [{ "key": "x-token", "value": "abc", "enabled": true }],
                    "query": [{ "key": "q", "value": "1", "enabled": true }],
                    "pathParams": [],
                    "bodyKind": "json",
                    "body": "{\"ok\":true}",
                    "form": [],
                    "multipart": [],
                    "auth": { "authType": "bearer", "bearerToken": "tok" },
                    "tests": "pulse.test('ok', () => {});",
                    "preRequestScript": "pulse.variables.set('a', 1);"
                }
            }]
        });
        let exported = export_collection(&payload, "postman").expect("export");
        let parsed: Value = serde_json::from_str(&exported).expect("json");
        let item = &parsed["item"][0]["item"][0];
        assert_eq!(item["request"]["auth"]["type"], "bearer");
        assert_eq!(item["request"]["body"]["mode"], "raw");
        assert_eq!(item["request"]["header"][0]["key"], "x-token");
        assert!(item["event"].as_array().unwrap().len() >= 2);
    }
}
