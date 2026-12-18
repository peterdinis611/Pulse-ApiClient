//! Insomnia v4 import/export.

use serde_json::{json, Value};

use super::common::{
    body_from_request, export_kv_rows, first_group_and_requests, parse_headers, parse_method,
    parse_query, str_field, uid,
};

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

/// Export first collection group as an Insomnia v4 export.
pub fn export_insomnia(payload: &Value) -> Result<String, String> {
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
