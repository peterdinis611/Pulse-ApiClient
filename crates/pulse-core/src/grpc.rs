//! Experimental gRPC helpers. Full protobuf reflection / invocation is not implemented yet.
//!
//! These utilities cover URL parsing, standard content-types / status names, and the
//! length-prefixed message framing used by gRPC and gRPC-Web — enough for desktop stubs,
//! CLI inspection, and MCP without pulling in a full protobuf stack.

use serde_json::{json, Value};

/// Parsed pieces of a gRPC target such as `grpc://host:50051/pkg.Service/Method`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcTarget {
    pub host: String,
    pub service: String,
    pub method: String,
    pub tls: bool,
}

/// Split a gRPC URL into `(host, service, method)`.
///
/// Accepts `grpc://`, `grpcs://`, `http://`, `https://`, or a bare `host:port/Service/Method`.
/// Service and method come from the first two path segments; missing segments yield empty strings.
pub fn parse_grpc_target(url: &str) -> (String, String, String) {
    let target = grpc_target(url);
    (target.host, target.service, target.method)
}

/// Same as [`parse_grpc_target`] but returns a struct (including TLS hint from the scheme).
pub fn grpc_target(url: &str) -> GrpcTarget {
    let trimmed = url.trim();
    let (without_scheme, tls) = match trimmed.find("://") {
        Some(index) => {
            let scheme = trimmed[..index].to_ascii_lowercase();
            let tls = matches!(scheme.as_str(), "grpcs" | "https");
            (&trimmed[index + 3..], tls)
        }
        None => (trimmed, false),
    };
    let without_query = without_scheme
        .split(|c| c == '?' || c == '#')
        .next()
        .unwrap_or("");
    let mut parts = without_query.splitn(2, '/');
    let host = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("");
    let mut segments = path.split('/').filter(|segment| !segment.is_empty());
    let service = segments.next().unwrap_or("").to_string();
    let method = segments.next().unwrap_or("").to_string();
    GrpcTarget {
        host,
        service,
        method,
        tls,
    }
}

/// Build `grpc://` or `grpcs://` URL from parts (omits empty trailing segments).
pub fn build_grpc_url(host: &str, service: &str, method: &str) -> String {
    build_grpc_url_with_tls(host, service, method, false)
}

pub fn build_grpc_url_with_tls(host: &str, service: &str, method: &str, tls: bool) -> String {
    let scheme = if tls { "grpcs" } else { "grpc" };
    let mut url = format!("{scheme}://{}", host.trim());
    let service = service.trim();
    let method = method.trim();
    if !service.is_empty() {
        url.push('/');
        url.push_str(service);
        if !method.is_empty() {
            url.push('/');
            url.push_str(method);
        }
    }
    url
}

pub fn is_grpc_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("grpc://") || lower.starts_with("grpcs://")
}

/// Default port when the host has none (`443` for TLS, otherwise `50051`).
pub fn default_grpc_port(tls: bool) -> u16 {
    if tls {
        443
    } else {
        50051
    }
}

/// Ensure `host` includes a port, using [`default_grpc_port`] when missing.
pub fn ensure_grpc_port(host: &str, tls: bool) -> String {
    let host = host.trim();
    if host.is_empty() {
        return host.to_string();
    }
    if host.starts_with('[') {
        // IPv6 literal — only treat as ported when `]:port` is present.
        if host.rfind("]:").is_some() {
            return host.to_string();
        }
        return format!("{host}:{}", default_grpc_port(tls));
    }
    // Bare hostname / IPv4: last `:` with all-digit suffix ⇒ already has a port.
    if let Some(index) = host.rfind(':') {
        let suffix = &host[index + 1..];
        if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) {
            return host.to_string();
        }
    }
    format!("{host}:{}", default_grpc_port(tls))
}

pub fn grpc_content_type() -> &'static str {
    "application/grpc"
}

pub fn grpc_web_content_type(protobuf: bool) -> &'static str {
    if protobuf {
        "application/grpc-web+proto"
    } else {
        "application/grpc-web+json"
    }
}

/// Common gRPC status code → name (subset of google.rpc.Code).
pub fn grpc_status_name(code: i32) -> &'static str {
    match code {
        0 => "OK",
        1 => "CANCELLED",
        2 => "UNKNOWN",
        3 => "INVALID_ARGUMENT",
        4 => "DEADLINE_EXCEEDED",
        5 => "NOT_FOUND",
        6 => "ALREADY_EXISTS",
        7 => "PERMISSION_DENIED",
        8 => "RESOURCE_EXHAUSTED",
        9 => "FAILED_PRECONDITION",
        10 => "ABORTED",
        11 => "OUT_OF_RANGE",
        12 => "UNIMPLEMENTED",
        13 => "INTERNAL",
        14 => "UNAVAILABLE",
        15 => "DATA_LOSS",
        16 => "UNAUTHENTICATED",
        _ => "UNKNOWN",
    }
}

pub fn is_grpc_ok(code: i32) -> bool {
    code == 0
}

/// Encode a single gRPC / gRPC-Web length-prefixed frame.
/// Layout: `1 byte flags | 4 byte big-endian length | message bytes`.
pub fn encode_grpc_frame(message: &[u8], compressed: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + message.len());
    out.push(if compressed { 1 } else { 0 });
    let len = message.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(message);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcFrame {
    pub compressed: bool,
    pub message: Vec<u8>,
}

/// Decode concatenated gRPC frames from a buffer. Stops at the first incomplete frame.
pub fn decode_grpc_frames(buffer: &[u8]) -> Result<Vec<GrpcFrame>, String> {
    let mut frames = Vec::new();
    let mut offset = 0usize;
    while offset + 5 <= buffer.len() {
        let flags = buffer[offset];
        let len = u32::from_be_bytes([
            buffer[offset + 1],
            buffer[offset + 2],
            buffer[offset + 3],
            buffer[offset + 4],
        ]) as usize;
        offset += 5;
        if offset + len > buffer.len() {
            return Err(format!(
                "incomplete gRPC frame: need {len} bytes, have {}",
                buffer.len() - offset
            ));
        }
        frames.push(GrpcFrame {
            compressed: flags & 1 == 1,
            message: buffer[offset..offset + len].to_vec(),
        });
        offset += len;
    }
    if offset != buffer.len() {
        return Err(format!(
            "trailing {} byte(s) after gRPC frames",
            buffer.len() - offset
        ));
    }
    Ok(frames)
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_target() {
        let target = grpc_target("grpc://localhost:50051/helloworld.Greeter/SayHello");
        assert_eq!(target.host, "localhost:50051");
        assert_eq!(target.service, "helloworld.Greeter");
        assert_eq!(target.method, "SayHello");
        assert!(!target.tls);
    }

    #[test]
    fn parses_tls_and_query() {
        let target = grpc_target("grpcs://api.example.com/pkg.Svc/Do?x=1");
        assert!(target.tls);
        assert_eq!(target.method, "Do");
        assert_eq!(ensure_grpc_port(&target.host, true), "api.example.com:443");
    }

    #[test]
    fn missing_segments_are_empty() {
        assert_eq!(
            parse_grpc_target("grpcs://host:1"),
            ("host:1".into(), String::new(), String::new())
        );
        assert_eq!(
            parse_grpc_target("https://host/Svc"),
            ("host".into(), "Svc".into(), String::new())
        );
    }

    #[test]
    fn builds_url_round_trip() {
        let url = build_grpc_url("localhost:50051", "a.B", "C");
        assert_eq!(url, "grpc://localhost:50051/a.B/C");
        assert_eq!(grpc_target(&url).method, "C");
    }

    #[test]
    fn frames_round_trip() {
        let payload = b"hello";
        let encoded = encode_grpc_frame(payload, false);
        let frames = decode_grpc_frames(&encoded).unwrap();
        assert_eq!(frames.len(), 1);
        assert!(!frames[0].compressed);
        assert_eq!(frames[0].message, payload);
    }

    #[test]
    fn trailers_and_status() {
        let trailers = parse_grpc_trailers("grpc-status: 5\ngrpc-message: missing\nx-custom: a\n");
        assert_eq!(trailers["status"], 5);
        assert_eq!(trailers["statusName"], "NOT_FOUND");
        assert_eq!(trailers["ok"], false);
        assert_eq!(trailers["message"], "missing");
        assert_eq!(grpc_status_name(0), "OK");
    }

    #[test]
    fn describe_includes_full_method() {
        let info = describe_grpc_target("grpc://localhost/pkg.Svc/Run");
        assert_eq!(info["fullMethod"], "/pkg.Svc/Run");
        assert_eq!(info["hostWithPort"], "localhost:50051");
    }
}
