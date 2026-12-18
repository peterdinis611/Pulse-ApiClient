//! Bruno import/export.

use serde_json::{json, Value};

use super::common::{
    body_from_request, first_group_and_requests, group_requests_for_export, parse_headers,
    parse_method, parse_query, str_field, uid,
};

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

/// Export first collection group as a Bruno JSON collection.
pub fn export_bruno(payload: &Value) -> Result<String, String> {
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
