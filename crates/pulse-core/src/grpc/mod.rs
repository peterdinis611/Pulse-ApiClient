//! Experimental gRPC helpers. Full protobuf reflection / invocation is not implemented yet.
//!
//! These utilities cover URL parsing, standard content-types / status names, and the
//! length-prefixed message framing used by gRPC and gRPC-Web — enough for desktop stubs,
//! CLI inspection, and MCP without pulling in a full protobuf stack.

mod describe;
mod frame;
mod target;

pub use describe::{describe_grpc_target, parse_grpc_trailers};
pub use frame::{decode_grpc_frames, encode_grpc_frame, GrpcFrame};
pub use target::{
    build_grpc_url, build_grpc_url_with_tls, default_grpc_port, ensure_grpc_port, grpc_content_type,
    grpc_status_name, grpc_target, grpc_web_content_type, is_grpc_ok, is_grpc_url, parse_grpc_target,
    GrpcTarget,
};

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
