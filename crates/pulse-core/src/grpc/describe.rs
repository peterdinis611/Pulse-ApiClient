//! Trailers + JSON describe helpers.

use serde_json::{json, Value};

use super::target::{
    build_grpc_url_with_tls, ensure_grpc_port, grpc_content_type, grpc_status_name, grpc_target,
    grpc_web_content_type, is_grpc_ok,
};

/// Parse `grpc-status` / `grpc-message` style trailer map from a header block.
pub fn parse_grpc_trailers(raw: &str) -> Value {
    let mut status: Option<i32> = None;
    let mut message = String::new();
    let mut other = serde_json::Map::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "grpc-status" => {
                status = value.parse().ok();
            }
            "grpc-message" => {
                message = value.to_string();
            }
            _ => {
                other.insert(key, json!(value));
            }
        }
    }
    let code = status.unwrap_or(0);
    json!({
        "status": code,
        "statusName": grpc_status_name(code),
        "ok": is_grpc_ok(code),
        "message": message,
        "headers": other,
    })
}

/// JSON summary of a target — handy for CLI / MCP inspection.
pub fn describe_grpc_target(url: &str) -> Value {
    let target = grpc_target(url);
    let host_with_port = ensure_grpc_port(&target.host, target.tls);
    json!({
        "url": build_grpc_url_with_tls(&target.host, &target.service, &target.method, target.tls),
        "host": target.host,
        "hostWithPort": host_with_port,
        "service": target.service,
        "method": target.method,
        "tls": target.tls,
        "contentType": grpc_content_type(),
        "webContentType": grpc_web_content_type(true),
        "fullMethod": if target.service.is_empty() {
            String::new()
        } else if target.method.is_empty() {
            format!("/{}", target.service)
        } else {
            format!("/{}/{}", target.service, target.method)
        },
    })
}

