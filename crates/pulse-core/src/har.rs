//! HAR 1.2 → Pulse collection dump (and reverse helpers).

use serde_json::{json, Map, Value};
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

fn kv(key: &str, value: &str) -> Value {
    json!({ "id": uid("kv"), "key": key, "value": value, "enabled": true })
}

/// Convert a HAR object into a Pulse dump `{ collectionGroups, collections }`.
pub fn har_to_pulse(har: &Value) -> Value {
    let entries = har
        .pointer("/log/entries")
        .or_else(|| har.get("entries"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let collection_id = uid("col");
    let name = har
        .pointer("/log/creator/name")
        .and_then(|v| v.as_str())
        .unwrap_or("HAR import");
    let mut requests = Vec::new();
    for entry in entries {
        let request = entry.get("request").cloned().unwrap_or(Value::Null);
        let url = request
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            continue;
        }
        let method = request
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("GET")
            .to_uppercase();
        let headers: Vec<Value> = request
            .get("headers")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let key = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if key.is_empty() || key.starts_with(':') {
                    return None;
                }
                let value = item.get("value").and_then(|v| v.as_str()).unwrap_or("");
                Some(kv(key, value))
            })
            .collect();
        let query: Vec<Value> = request
            .get("queryString")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let key = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if key.is_empty() {
                    return None;
                }
                let value = item.get("value").and_then(|v| v.as_str()).unwrap_or("");
                Some(kv(key, value))
            })
            .collect();
        let post = request.get("postData").cloned().unwrap_or(Value::Null);
        let mime = post
            .get("mimeType")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let body = post
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let (body_kind, form, body_out) = if mime == "application/json" {
            ("json", Vec::new(), body)
        } else if mime == "application/x-www-form-urlencoded" || mime == "multipart/form-data" {
            let form: Vec<Value> = post
                .get("params")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|item| {
                    let key = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    if key.is_empty() {
                        return None;
                    }
                    let value = item.get("value").and_then(|v| v.as_str()).unwrap_or("");
                    Some(kv(key, value))
                })
                .collect();
            ("form", form, String::new())
        } else if !body.is_empty() {
            ("raw", Vec::new(), body)
        } else {
            ("none", Vec::new(), String::new())
        };
        let path = url
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').nth(1).map(|_| {
                let after = rest.find('/').map(|i| &rest[i..]).unwrap_or("/");
                after.split('?').next().unwrap_or("/")
            }))
            .unwrap_or("/");
        let path = if path.is_empty() { "/" } else { path };
        let req_name = format!("{method} {path}");
        let api_request = json!({
            "id": uid("req"),
            "name": req_name,
            "protocol": "http",
            "method": method,
            "url": url,
            "headers": headers,
            "query": query,
            "pathParams": [],
            "bodyKind": body_kind,
            "body": body_out,
            "form": form,
            "multipart": [],
            "auth": { "authType": "inherit" },
            "tests": "",
            "preRequestScript": ""
        });
        requests.push(json!({
            "id": uid("saved"),
            "name": req_name,
            "collectionId": collection_id,
            "request": api_request
        }));
    }
    json!({
        "version": 1,
        "collectionGroups": [{
            "id": collection_id,
            "name": name,
            "source": "pulse",
            "folders": []
        }],
        "collections": requests
    })
}

/// Export Pulse dump / history as HAR 1.2.
pub fn pulse_to_har(payload: &Value) -> Value {
    if payload.get("log").is_some() {
        return payload.clone();
    }
    if let Some(history) = payload.get("history").and_then(|v| v.as_array()) {
        return history_to_har(history, "Pulse", env!("CARGO_PKG_VERSION"));
    }
    let collections = payload
        .get("collections")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let entries: Vec<Value> = collections
        .iter()
        .map(|item| {
            json!({
                "request": item.get("request").cloned().unwrap_or(item.clone()),
                "source": "cli"
            })
        })
        .collect();
    history_to_har(&entries, "Pulse", env!("CARGO_PKG_VERSION"))
}

fn enabled_pairs(rows: Option<&Value>) -> Vec<Value> {
    rows.and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter(|item| item.get("enabled") != Some(&Value::Bool(false)))
        .filter_map(|item| {
            let key = item.get("key").and_then(|v| v.as_str()).unwrap_or("").trim();
            if key.is_empty() {
                return None;
            }
            Some(json!({
                "name": key,
                "value": item.get("value").and_then(|v| v.as_str()).unwrap_or("")
            }))
        })
        .collect()
}

pub fn history_to_har(entries: &[Value], creator: &str, version: &str) -> Value {
    let mut har_entries = Vec::new();
    for entry in entries {
        let request = entry
            .get("request")
            .cloned()
            .unwrap_or_else(|| entry.clone());
        if !request.is_object() {
            continue;
        }
        let method = request
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("GET")
            .to_uppercase();
        let url = request
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if url.is_empty() {
            continue;
        }
        let headers = enabled_pairs(request.get("headers"));
        let query = enabled_pairs(request.get("query"));
        let response = entry.get("response").cloned().unwrap_or(Value::Object(Map::new()));
        let status = response.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
        let elapsed = response
            .get("elapsedMs")
            .or_else(|| response.get("elapsed_ms"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let size = response
            .get("sizeBytes")
            .or_else(|| response.get("size_bytes"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        har_entries.push(json!({
            "startedDateTime": entry.get("sentAt").or_else(|| entry.get("sent_at")).cloned().unwrap_or(json!("")),
            "time": elapsed,
            "request": {
                "method": method,
                "url": url,
                "httpVersion": "HTTP/1.1",
                "cookies": [],
                "headers": headers,
                "queryString": query,
                "headersSize": -1,
                "bodySize": 0
            },
            "response": {
                "status": status,
                "statusText": if status == 0 { "".into() } else { status.to_string() },
                "httpVersion": "HTTP/1.1",
                "cookies": [],
                "headers": [],
                "content": {
                    "size": size,
                    "mimeType": "application/octet-stream",
                    "text": "",
                    "comment": "Pulse history stores status/timing/size only"
                },
                "redirectURL": "",
                "headersSize": -1,
                "bodySize": size
            },
            "cache": {},
            "timings": {
                "blocked": -1, "dns": -1, "connect": -1,
                "send": 0, "wait": elapsed, "receive": 0, "ssl": -1
            },
            "comment": format!("pulse:{}", entry.get("source").and_then(|v| v.as_str()).unwrap_or("desktop"))
        }));
    }
    json!({
        "log": {
            "version": "1.2",
            "creator": { "name": creator, "version": version },
            "entries": har_entries
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_get() {
        let har = json!({
            "log": {
                "creator": { "name": "Chrome" },
                "entries": [{
                    "request": {
                        "method": "GET",
                        "url": "https://api.test/pets",
                        "headers": [{ "name": "Accept", "value": "application/json" }],
                        "queryString": []
                    }
                }]
            }
        });
        let pulse = har_to_pulse(&har);
        assert_eq!(pulse["collections"].as_array().unwrap().len(), 1);
    }
}
