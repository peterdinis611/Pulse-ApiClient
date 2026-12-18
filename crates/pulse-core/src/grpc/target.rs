//! URL / host / content-type helpers for gRPC targets.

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

