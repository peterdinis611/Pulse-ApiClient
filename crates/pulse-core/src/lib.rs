pub mod agent;
pub mod agent_memory;
pub mod agent_rag;
pub mod bench;
pub mod collection_run;
pub mod collections_transfer;
pub mod contract;
pub mod curl;
pub mod git_cmd;
pub mod graphql;
pub mod graphql_ws;
pub mod grpc;
pub mod har;
pub mod history_analytics;
pub mod http_meta;
pub mod inherit;
pub mod json_assertions;
pub mod json_diff;
pub mod json_path;
pub mod json_schema;
pub mod junit;
pub mod mock_server;
pub mod openapi_ops;
pub mod path_params;
pub mod prepare;
pub mod report;
pub mod script_engine;
pub mod secrets;
pub mod simple_http;
pub mod snippets;
pub mod sse;
pub mod test_runner;
pub mod types;
pub mod vars;
pub mod workspace_fs;

pub use agent::{
    execute_agent_intent, route_agent_input, run_agent, AgentExecuteOptions, AgentIntent, AgentResult,
    AGENT_HELP_TEXT,
};
pub use agent_memory::{
    delete_fact, format_facts_markdown, get_fact, list_facts, local_facts_path, parse_remember_pair,
    prune_expired_facts, search_facts, upsert_fact, workspace_facts_path, MemoryFact, MemoryScope,
    UpsertFactInput,
};
pub use agent_rag::{
    doc_from_history_entry, doc_from_request_history, docs_from_request_rows,
    format_rag_context_block, format_rag_hits_markdown, load_rag_docs, parse_hybrid_query,
    prune_rag_index, rag_index_path, rebuild_rag_index, related_context, remove_rag_docs,
    search_documents, search_rag, upsert_rag_docs, upsert_rag_document, HybridFilters, RagDocument,
    RagHit,
};
pub use bench::{aggregate_bench_runs, compare_bench, run_bench, run_bench_with_progress};
pub use collection_run::{
    run_collection, run_collection_with_progress, CollectionRunInput, CollectionRunResult, CollectionRunStep,
};
pub use collections_transfer::{
    detect_format as detect_collection_format, export_collection, import_collection,
};
pub use curl::{curl_to_payload, payload_to_curl};
pub use grpc::{
    build_grpc_url, build_grpc_url_with_tls, decode_grpc_frames, describe_grpc_target,
    encode_grpc_frame, ensure_grpc_port, grpc_content_type, grpc_status_name, grpc_target,
    grpc_web_content_type, is_grpc_ok, is_grpc_url, parse_grpc_target, parse_grpc_trailers,
    GrpcFrame, GrpcTarget,
};
pub use har::{har_to_pulse, history_to_har, pulse_to_har};
pub use history_analytics::{
    compact_endpoint_paths, empty_analytics, endpoint_key, format_history_analytics_markdown,
    format_ms as format_history_ms, format_percent as format_history_percent, is_failed_status,
    percentile as history_percentile, status_bucket, summarize_history, summarize_history_json,
    EndpointStat, HistoryAnalytics, SeriesPoint, StatusBucket,
};
pub use http_meta::{
    content_type_mime, is_graphql_content_type, is_json_content_type, is_safe_method,
    looks_like_json_body, parse_rate_limit_headers, parse_retry_after, rate_limit_to_json,
    status_bucket as http_status_bucket, status_class, RateLimitInfo, RetryAfter, StatusClass,
};
pub use junit::to_junit;
pub use report::{summarize_run, summarize_run_value};
pub use git_cmd::{git_add, git_commit, git_diff_stat, git_status, GitFileStatus, GitStatus};
pub use graphql::{
    build_body as build_graphql_body, build_body_raw as build_graphql_body_raw,
    example_queries_from_summary as graphql_example_queries,
    format_response as format_graphql_response, list_operations as list_graphql_operations,
    response_error_count as graphql_response_error_count,
    summarize_schema as summarize_graphql_schema, validate as validate_graphql, INTROSPECTION_QUERY,
};
pub use mock_server::{
    routes_from_saved_requests, start_mock_server, start_mock_server_on, start_mock_server_with_delay,
    MockRoute, MockServer, MockServerHandle, LOCKED_MOCK_PORT,
};
pub use test_runner::{
    read_json_path, run_http_tests, run_pre_request_script, run_pre_request_script_with_env, EnvMutation,
    PreRequestResult, TestCaseResult, TestRunResult,
};
pub use contract::{
    breaking_diff, check_response as check_response_contract, check_workspace, compare_to_schema,
    ContractReport, ResponseContractReport,
};
pub use json_diff::{
    compare as diff_compare, compare_raw as diff_compare_raw, compare_raw_report as diff_compare_raw_report,
    compare_report as diff_compare_report, path_changes as diff_path_changes, pretty_any,
    pretty_any_sorted, unified_lines,
};
pub use json_schema::validate_json as validate_json_schema;
pub use openapi_ops::{convert as openapi_convert, export_spec as openapi_export_spec, list_operations as openapi_list_operations};
pub use path_params::apply_path_params;
pub use prepare::{interpolate_request, to_http_payload};
pub use snippets::generate as generate_snippet;
pub use sse::{
    collect_sse, filter_events as filter_sse_events, latest_event_id as latest_sse_event_id,
    latest_retry_ms as latest_sse_retry_ms, next_event_boundary, parse_sse_block, parse_sse_text,
    summarize_events as summarize_sse_events, ws_close_code_label, ParsedSseEvent, SseBuffer,
    SseCollectOptions,
};
pub use types::{
    ApiRequestDto, AuthConfig, EnvVariable, HttpRequestPayload, HttpResponsePayload, KeyValue,
};
pub use vars::substitute_variables;
pub use workspace_fs::{
    append_agent_history, delete_request, init_workspace, is_mutating_method, list_pending, load_workspace,
    migrate_pulse_json_dumps, read_agent_history, save_workspace, write_pending, GitWorkspacePayload,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{HttpResponsePayload, ResponseHeader};

    fn sample_response(status: u16, body: &str, elapsed_ms: u64) -> HttpResponsePayload {
        HttpResponsePayload {
            status,
            status_text: "OK".into(),
            headers: vec![ResponseHeader {
                key: "Content-Type".into(),
                value: "application/json".into(),
            }],
            body: body.into(),
            body_encoding: "utf8".into(),
            elapsed_ms,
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
        }
    }

    #[test]
    fn boa_runs_real_javascript() {
        let script = r#"
pulse.test("math", function () {
    var n = 1 + 1;
    pulse.expect(n).to.eql(2);
});
"#;
        let result = run_http_tests(script, &sample_response(200, "{}", 10));
        assert_eq!(result.passed, 1, "{:?}", result.results);
    }

    #[test]
    fn boa_reads_json_and_legacy_pm() {
        let script = r#"
pm.test("Has id", function () {
    var jsonData = pm.response.json();
    pm.expect(jsonData.id).to.eql(42);
});
"#;
        let result = run_http_tests(script, &sample_response(200, r#"{"id":42}"#, 50));
        assert_eq!(result.passed, 1, "{:?}", result.results);
    }

    #[test]
    fn pre_request_concatenates_in_js() {
        let result = run_pre_request_script(r#"pulse.environment.set("token", "abc" + "123");"#);
        assert_eq!(result.mutations.len(), 1);
        assert_eq!(result.mutations[0].value, "abc123");
    }
}

