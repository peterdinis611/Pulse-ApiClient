//! Shared MCP helpers (args, HTTP builders, workspace root).
use pulse_core::types::{
    AuthConfig, EnvVariable, HttpRequestPayload, HttpResponsePayload, KeyValue, ResponseHeader,
    SavedRequestDto,
};
use pulse_core::workspace_fs::load_workspace;
use pulse_core::{CollectionRunInput, GitWorkspacePayload, MemoryScope};
use serde_json::{json, Value};

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) fn workspace_root() -> Result<String, String> {
    std::env::var("PULSE_WORKSPACE").map_err(|_| "PULSE_WORKSPACE is not set".into())
}

pub(crate) fn text(body: impl Into<String>, error: bool) -> Value {
    let mut payload = json!({ "content": [{ "type": "text", "text": body.into() }] });
    if error {
        payload["isError"] = json!(true);
    }
    payload
}

pub(crate) fn json_text(value: &Value, error: bool) -> Value {
    text(serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into()), error)
}

pub(crate) fn arg_str(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

pub(crate) fn confirmed(args: &Value) -> bool {
    args.get("confirm") == Some(&Value::Bool(true))
}

pub(crate) fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

pub(crate) fn kv_list(value: Option<&Value>) -> Vec<KeyValue> {
    match value {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(key, item)| KeyValue {
                key: key.clone(),
                value: value_to_string(item),
                enabled: true,
            })
            .collect(),
        Some(Value::Array(_)) => serde_json::from_value(value.cloned().unwrap_or(Value::Null)).unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub(crate) fn http_payload_from_args(args: &Value) -> Result<HttpRequestPayload, String> {
    for key in ["request", "payload"] {
        if let Some(value) = args.get(key) {
            match value {
                Value::String(raw) => {
                    return serde_json::from_str(raw).map_err(|e| e.to_string());
                }
                other => return serde_json::from_value(other.clone()).map_err(|e| e.to_string()),
            }
        }
    }
    let method = arg_str(args, "method");
    let url = arg_str(args, "url");
    if method.trim().is_empty() || url.trim().is_empty() {
        return Err("request/payload object (or method+url) is required".into());
    }
    Ok(HttpRequestPayload {
        method,
        url,
        headers: kv_list(args.get("headers")),
        query: kv_list(args.get("query")),
        body_kind: {
            let kind = arg_str(args, "bodyKind");
            if kind.is_empty() {
                "none".into()
            } else {
                kind
            }
        },
        body: arg_str(args, "body"),
        form: kv_list(args.get("form")),
        multipart: Vec::new(),
        auth: AuthConfig::default(),
        use_cache: Some(false),
        request_id: None,
        timeout_ms: None,
    })
}

pub(crate) fn extra_vars(args: &Value) -> Vec<EnvVariable> {
    let Some(env) = args.get("env").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    env.iter()
        .map(|(key, value)| EnvVariable {
            id: key.clone(),
            key: key.clone(),
            value: value_to_string(value),
            enabled: true,
            secret: key.starts_with("secret."),
        })
        .collect()
}

pub(crate) fn find_saved<'a>(payload: &'a GitWorkspacePayload, needle: &str) -> Option<&'a SavedRequestDto> {
    payload.collections.iter().find(|item| {
        item.id == needle || item.name == needle || item.file_path.as_deref() == Some(needle)
    })
}

pub(crate) fn merged_vars(
    payload: &GitWorkspacePayload,
    saved: &SavedRequestDto,
    args: &Value,
) -> Vec<EnvVariable> {
    let mut vars = Vec::new();
    if let Some(group) = payload
        .collection_groups
        .iter()
        .find(|group| group.id == saved.collection_id)
    {
        vars.extend(group.variables.iter().filter(|item| item.enabled).cloned());
    }
    let env_name = arg_str(args, "envName");
    if !env_name.is_empty() {
        if let Some(env) = payload
            .environments
            .iter()
            .find(|item| item.name == env_name || item.id == env_name)
        {
            vars.extend(env.variables.iter().filter(|item| item.enabled).cloned());
        }
    }
    vars.extend(payload.secrets.clone());
    vars.extend(extra_vars(args));
    vars
}

pub(crate) fn http_from_args(args: &Value) -> HttpRequestPayload {
    let method = arg_str(args, "method");
    let method = if method.is_empty() { "GET".into() } else { method };
    let mut auth = AuthConfig {
        auth_type: arg_str(args, "authType"),
        bearer_token: args.get("bearerToken").and_then(|v| v.as_str()).map(str::to_string),
        basic_username: args.get("basicUsername").and_then(|v| v.as_str()).map(str::to_string),
        basic_password: args.get("basicPassword").and_then(|v| v.as_str()).map(str::to_string),
        api_key_key: args.get("apiKeyKey").and_then(|v| v.as_str()).map(str::to_string),
        api_key_value: args.get("apiKeyValue").and_then(|v| v.as_str()).map(str::to_string),
        api_key_in: args.get("apiKeyIn").and_then(|v| v.as_str()).map(str::to_string),
    };
    if auth.auth_type.is_empty() && auth.bearer_token.as_deref().is_some_and(|item| !item.is_empty()) {
        auth.auth_type = "bearer".into();
    }
    let body = arg_str(args, "body");
    let mut body_kind = arg_str(args, "bodyKind");
    if body_kind.is_empty() {
        body_kind = if body.is_empty() { "none".into() } else { "json".into() };
    }
    HttpRequestPayload {
        method,
        url: arg_str(args, "url"),
        headers: kv_list(args.get("headers")),
        query: kv_list(args.get("query")),
        body_kind,
        body,
        form: kv_list(args.get("form")),
        multipart: Vec::new(),
        auth,
        use_cache: None,
        request_id: None,
        timeout_ms: None,
    }
}

pub(crate) fn response_from_args(args: &Value) -> Result<HttpResponsePayload, String> {
    if let Some(raw) = args.get("response") {
        if let Ok(parsed) = serde_json::from_value::<HttpResponsePayload>(raw.clone()) {
            return Ok(parsed);
        }
        if let Some(obj) = raw.as_object() {
            let body = obj
                .get("body")
                .map(value_to_string)
                .unwrap_or_default();
            let status = obj
                .get("status")
                .and_then(|v| v.as_u64())
                .unwrap_or(200) as u16;
            return Ok(HttpResponsePayload {
                status,
                status_text: obj
                    .get("statusText")
                    .and_then(|v| v.as_str())
                    .unwrap_or("OK")
                    .to_string(),
                headers: Vec::new(),
                body: body.clone(),
                body_encoding: "utf8".into(),
                elapsed_ms: obj.get("elapsedMs").and_then(|v| v.as_u64()).unwrap_or(0),
                dns_ms: None,
                tls_ms: None,
                ttfb_ms: None,
                download_ms: None,
                total_ms: None,
                size_bytes: body.len(),
                content_type: obj
                    .get("contentType")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                from_cache: false,
                cache_age_ms: None,
                request_id: None,
            });
        }
    }
    let body = arg_str(args, "body");
    if body.is_empty() && args.get("response").is_none() {
        return Err("response or body is required".into());
    }
    let status = args.get("status").and_then(|v| v.as_u64()).unwrap_or(200) as u16;
    Ok(HttpResponsePayload {
        status,
        status_text: "OK".into(),
        headers: vec![ResponseHeader {
            key: "Content-Type".into(),
            value: "application/json".into(),
        }],
        body: body.clone(),
        body_encoding: "utf8".into(),
        elapsed_ms: 0,
        dns_ms: None,
        tls_ms: None,
        ttfb_ms: None,
        download_ms: None,
        total_ms: None,
        size_bytes: body.len(),
        content_type: Some("application/json".into()),
        from_cache: false,
        cache_age_ms: None,
        request_id: None,
    })
}

pub(crate) fn collection_run_from_workspace(args: &Value) -> Result<CollectionRunInput, String> {
    if let Some(raw) = args.get("input") {
        return serde_json::from_value(raw.clone()).map_err(|error| error.to_string());
    }
    let root = workspace_root()?;
    let payload = load_workspace(&root)?;
    let collection_id = arg_str(args, "collectionId");
    let collection_id = if collection_id.is_empty() {
        payload
            .collection_groups
            .first()
            .map(|group| group.id.clone())
            .unwrap_or_default()
    } else {
        collection_id
    };
    if collection_id.is_empty() {
        return Err("collectionId is required (or pass a full input object)".into());
    }
    let group = payload
        .collection_groups
        .iter()
        .find(|item| item.id == collection_id || item.name == collection_id)
        .ok_or_else(|| format!("Collection not found: {collection_id}"))?;
    let folder_path = {
        let value = arg_str(args, "folderPath");
        if value.is_empty() {
            None
        } else {
            Some(value)
        }
    };
    let requests: Vec<_> = payload
        .collections
        .iter()
        .filter(|item| item.collection_id == group.id)
        .filter(|item| match &folder_path {
            None => true,
            Some(path) => {
                let folder = item.folder.as_deref().unwrap_or("");
                folder == path || folder.starts_with(&format!("{path}/"))
            }
        })
        .cloned()
        .collect();
    if requests.is_empty() {
        return Err("No requests in that collection".into());
    }
    let env_name = arg_str(args, "envName");
    let environment = if env_name.is_empty() {
        payload.environments.first().cloned()
    } else {
        payload
            .environments
            .iter()
            .find(|item| item.name == env_name || item.id == env_name)
            .cloned()
    };
    Ok(CollectionRunInput {
        collection_id: group.id.clone(),
        collection_name: group.name.clone(),
        requests,
        environment,
        globals: Vec::new(),
        collection: Some(group.clone()),
        data_rows: Vec::new(),
        data_file_name: None,
        folder_path,
        concurrency: None,
        max_retries: None,
    })
}


pub(crate) fn chrono_like_id() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_else(|_| "0".into())
}

pub(crate) fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}


pub(crate) fn parse_memory_scope(raw: &str) -> Option<MemoryScope> {
    if raw.is_empty() {
        None
    } else {
        MemoryScope::parse(raw)
    }
}

