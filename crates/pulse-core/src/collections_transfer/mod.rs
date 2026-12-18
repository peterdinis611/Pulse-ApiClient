//! Postman / Bruno / Insomnia ↔ Pulse dump (import-focused parity with Python MCP).

mod bruno;
mod common;
mod insomnia;
mod postman;

pub use bruno::{export_bruno, import_bruno};
pub use insomnia::{export_insomnia, import_insomnia};
pub use postman::{export_postman, import_postman};

use serde_json::Value;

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

pub fn export_collection(payload: &Value, format: &str) -> Result<String, String> {
    match format {
        "postman" => export_postman(payload),
        "bruno" => export_bruno(payload),
        "insomnia" => export_insomnia(payload),
        other => Err(format!("format must be postman|bruno|insomnia, got {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::common::uid;
    use super::*;
    use serde_json::json;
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
