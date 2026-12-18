//! Tool catalog helpers for the Rust Pulse MCP server.

/// Tools added for parity with the Python MCP stream / contract surface.
pub const STREAM_AND_CONTRACT_TOOLS: &[&str] = &[
    "pulse_workspace_init",
    "pulse_workspace_migrate",
    "pulse_schema",
    "pulse_diff",
    "pulse_curl",
    "pulse_sse",
    "pulse_graphql_ws",
    "pulse_graphql",
    "pulse_agent",
];

/// Git porcelain + memory/RAG tools shared with the desktop agent surface.
pub const GIT_MEMORY_RAG_TOOLS: &[&str] = &[
    "pulse_git_status",
    "pulse_git_add",
    "pulse_git_commit",
    "pulse_git_diff_stat",
    "pulse_memory_list",
    "pulse_memory_get",
    "pulse_memory_search",
    "pulse_memory_upsert",
    "pulse_memory_delete",
    "pulse_memory_prune",
    "pulse_memory_markdown",
    "pulse_rag_search",
    "pulse_rag_reindex",
    "pulse_rag_related",
    "pulse_rag_prune",
    "pulse_rag_upsert",
    "pulse_rag_remove",
    "pulse_rag_context",
];

/// Prepare / snippet / path / OpenAPI convert surfaces (parity with pulse-native + Python MCP).
pub const PREPARE_AND_SNIPPET_TOOLS: &[&str] = &[
    "pulse_format_curl",
    "pulse_snippet",
    "pulse_openapi_convert",
    "pulse_openapi_export",
    "pulse_path_params",
    "pulse_prepare",
    "pulse_json_path",
    "pulse_pretty",
    "pulse_unified_lines",
    "pulse_format_unified",
];

/// Validate / assert / summarize / redact helpers backed by pulse-core.
pub const ANALYTICS_AND_VALIDATE_TOOLS: &[&str] = &[
    "pulse_validate_schema",
    "pulse_json_assert",
    "pulse_diff_report",
    "pulse_diff_paths",
    "pulse_diff_raw",
    "pulse_sse_summarize",
    "pulse_graphql_examples",
    "pulse_graphql_validate",
    "pulse_graphql_errors",
    "pulse_redact",
    "pulse_ws_close_label",
    "pulse_pending_write",
];

/// Workspace dump / inherit / vars / OpenAPI export from loaded YAML.
pub const WORKSPACE_ENGINE_TOOLS: &[&str] = &[
    "pulse_workspace_save",
    "pulse_workspace_export_openapi",
    "pulse_history_append",
    "pulse_request_yaml",
    "pulse_is_mutating",
    "pulse_inherit",
    "pulse_merge_vars",
    "pulse_secrets_keys",
    "pulse_parse_remember",
];

/// Python MCP parity: bench / HAR / collections / junit / last-run / OpenAPI file flows.
pub const PYTHON_PARITY_TOOLS: &[&str] = &[
    "pulse_bench",
    "pulse_har",
    "pulse_import_collection",
    "pulse_export_collection",
    "pulse_write_collection",
    "pulse_openapi",
    "pulse_export_openapi",
    "pulse_workspace_import_openapi",
    "pulse_junit",
    "pulse_last_run",
    "pulse_validate_run",
    "pulse_filter_sse",
    "pulse_route_agent",
    "pulse_pretty_sorted",
    "pulse_logs",
];

/// Every named catalog group (for help + tests).
pub fn all_catalog_tools() -> Vec<&'static str> {
    STREAM_AND_CONTRACT_TOOLS
        .iter()
        .chain(GIT_MEMORY_RAG_TOOLS.iter())
        .chain(PREPARE_AND_SNIPPET_TOOLS.iter())
        .chain(ANALYTICS_AND_VALIDATE_TOOLS.iter())
        .chain(WORKSPACE_ENGINE_TOOLS.iter())
        .chain(PYTHON_PARITY_TOOLS.iter())
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_lists_new_tools() {
        assert!(STREAM_AND_CONTRACT_TOOLS.contains(&"pulse_sse"));
        assert!(STREAM_AND_CONTRACT_TOOLS.contains(&"pulse_graphql_ws"));
        assert!(STREAM_AND_CONTRACT_TOOLS.contains(&"pulse_graphql"));
        assert!(STREAM_AND_CONTRACT_TOOLS.contains(&"pulse_curl"));
        assert!(STREAM_AND_CONTRACT_TOOLS.contains(&"pulse_diff"));
        assert!(STREAM_AND_CONTRACT_TOOLS.contains(&"pulse_schema"));
        assert!(STREAM_AND_CONTRACT_TOOLS.contains(&"pulse_agent"));
    }

    #[test]
    fn catalog_lists_git_memory_rag() {
        for name in GIT_MEMORY_RAG_TOOLS {
            assert!(!name.is_empty());
        }
        assert!(GIT_MEMORY_RAG_TOOLS.contains(&"pulse_git_status"));
        assert!(GIT_MEMORY_RAG_TOOLS.contains(&"pulse_memory_upsert"));
        assert!(GIT_MEMORY_RAG_TOOLS.contains(&"pulse_memory_prune"));
        assert!(GIT_MEMORY_RAG_TOOLS.contains(&"pulse_rag_search"));
        assert!(GIT_MEMORY_RAG_TOOLS.contains(&"pulse_rag_prune"));
        assert!(GIT_MEMORY_RAG_TOOLS.contains(&"pulse_rag_upsert"));
        assert!(GIT_MEMORY_RAG_TOOLS.contains(&"pulse_memory_markdown"));
    }

    #[test]
    fn catalog_lists_prepare_snippet() {
        assert!(PREPARE_AND_SNIPPET_TOOLS.contains(&"pulse_snippet"));
        assert!(PREPARE_AND_SNIPPET_TOOLS.contains(&"pulse_prepare"));
        assert!(PREPARE_AND_SNIPPET_TOOLS.contains(&"pulse_openapi_convert"));
        assert!(PREPARE_AND_SNIPPET_TOOLS.contains(&"pulse_format_unified"));
    }

    #[test]
    fn catalog_lists_analytics_validate() {
        assert!(ANALYTICS_AND_VALIDATE_TOOLS.contains(&"pulse_validate_schema"));
        assert!(ANALYTICS_AND_VALIDATE_TOOLS.contains(&"pulse_sse_summarize"));
        assert!(ANALYTICS_AND_VALIDATE_TOOLS.contains(&"pulse_graphql_examples"));
        assert!(ANALYTICS_AND_VALIDATE_TOOLS.contains(&"pulse_graphql_validate"));
        assert!(ANALYTICS_AND_VALIDATE_TOOLS.contains(&"pulse_diff_raw"));
        assert!(ANALYTICS_AND_VALIDATE_TOOLS.contains(&"pulse_redact"));
    }

    #[test]
    fn catalog_lists_workspace_engine() {
        assert!(WORKSPACE_ENGINE_TOOLS.contains(&"pulse_workspace_save"));
        assert!(WORKSPACE_ENGINE_TOOLS.contains(&"pulse_inherit"));
        assert!(WORKSPACE_ENGINE_TOOLS.contains(&"pulse_workspace_export_openapi"));
        assert!(WORKSPACE_ENGINE_TOOLS.contains(&"pulse_secrets_keys"));
    }

    #[test]
    fn catalog_lists_python_parity() {
        assert!(PYTHON_PARITY_TOOLS.contains(&"pulse_bench"));
        assert!(PYTHON_PARITY_TOOLS.contains(&"pulse_har"));
        assert!(PYTHON_PARITY_TOOLS.contains(&"pulse_junit"));
        assert!(PYTHON_PARITY_TOOLS.contains(&"pulse_last_run"));
        assert!(PYTHON_PARITY_TOOLS.contains(&"pulse_route_agent"));
    }

    #[test]
    fn catalog_has_no_duplicates() {
        let mut seen = std::collections::HashSet::new();
        for name in all_catalog_tools() {
            assert!(seen.insert(name), "duplicate tool {name}");
        }
    }
}
