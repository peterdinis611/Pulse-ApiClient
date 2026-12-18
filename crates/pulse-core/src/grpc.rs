//! Experimental gRPC helpers. Full protobuf reflection / invocation is not implemented yet.

/// Parsed pieces of a gRPC target such as `grpc://host:50051/pkg.Service/Method`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcTarget {
    pub host: String,
    pub service: String,
    pub method: String,
}

/// Split a gRPC URL into `(host, service, method)`.
///
/// Accepts `grpc://`, `grpcs://`, `http://`, `https://`, or a bare `host:port/Service/Method`.
/// Service and method come from the first two path segments; missing segments yield empty strings.
pub fn parse_grpc_target(url: &str) -> (String, String, String) {
    let trimmed = url.trim();
    let without_scheme = match trimmed.find("://") {
        Some(index) => &trimmed[index + 3..],
        None => trimmed,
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
    (host, service, method)
}

/// Same as [`parse_grpc_target`] but returns a struct.
pub fn grpc_target(url: &str) -> GrpcTarget {
    let (host, service, method) = parse_grpc_target(url);
    GrpcTarget { host, service, method }
}

/// Build `grpc://host/Service/Method` from parts (omits empty trailing segments).
pub fn build_grpc_url(host: &str, service: &str, method: &str) -> String {
    let mut url = format!("grpc://{}", host.trim());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_target() {
        assert_eq!(
            parse_grpc_target("grpc://localhost:50051/helloworld.Greeter/SayHello"),
            ("localhost:50051".into(), "helloworld.Greeter".into(), "SayHello".into())
        );
    }

    #[test]
    fn parses_without_scheme_and_with_query() {
        assert_eq!(
            parse_grpc_target("api.example.com:443/pkg.Svc/Do?x=1"),
            ("api.example.com:443".into(), "pkg.Svc".into(), "Do".into())
        );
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
}
