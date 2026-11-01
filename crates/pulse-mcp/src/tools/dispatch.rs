//! Tool call dispatch.
use super::tools;
use crate::catalog::{
    ANALYTICS_AND_VALIDATE_TOOLS, GIT_MEMORY_RAG_TOOLS, PREPARE_AND_SNIPPET_TOOLS,
    STREAM_AND_CONTRACT_TOOLS, WORKSPACE_ENGINE_TOOLS,
};
use crate::prompts::list_prompts;
use crate::resources::workspace_resources;
use crate::state::MOCK_STATE;
use crate::util::{
    arg_str, chrono_like_id, collection_run_from_workspace, confirmed, extra_vars, find_saved,
    http_from_args, http_payload_from_args, json_text, merged_vars, now_rfc3339, parse_memory_scope,
    response_from_args, text, value_to_string, workspace_root,
};
use pulse_core::apply_path_params;
use pulse_core::breaking_diff;
use pulse_core::build_graphql_body_raw;
use pulse_core::check_workspace;
use pulse_core::collect_sse;
use pulse_core::compare_to_schema;
use pulse_core::curl_to_payload;
use pulse_core::delete_fact;
use pulse_core::diff_compare;
use pulse_core::diff_compare_raw;
use pulse_core::diff_compare_raw_report;
use pulse_core::diff_compare_report;
use pulse_core::diff_path_changes;
use pulse_core::format_facts_markdown;
use pulse_core::format_graphql_response;
use pulse_core::format_rag_context_block;
use pulse_core::format_rag_hits_markdown;
use pulse_core::generate_snippet;
use pulse_core::get_fact;
use pulse_core::git_add;
use pulse_core::git_commit;
use pulse_core::git_diff_stat;
use pulse_core::git_status;
use pulse_core::graphql_example_queries;
use pulse_core::graphql_response_error_count;
use pulse_core::graphql_ws::{
    complete as gql_complete, connection_init, connection_init_payload_from_auth, parse_message,
    ping as gql_ping, pong as gql_pong, start as gql_start, stop as gql_stop,
    subscribe as gql_subscribe, GRAPHQL_WS_PROTOCOLS,
};
use pulse_core::inherit::apply_request_inheritance;
use pulse_core::init_workspace;
use pulse_core::interpolate_request;
use pulse_core::json_assertions::run_json_assertions;
use pulse_core::json_diff::format_unified;
use pulse_core::list_facts;
use pulse_core::list_graphql_operations;
use pulse_core::migrate_pulse_json_dumps;
use pulse_core::openapi_convert;
use pulse_core::openapi_export_spec;
use pulse_core::openapi_ops::list_operations;
use pulse_core::parse_remember_pair;
use pulse_core::parse_sse_text;
use pulse_core::payload_to_curl;
use pulse_core::pretty_any;
use pulse_core::prune_expired_facts;
use pulse_core::prune_rag_index;
use pulse_core::read_json_path;
use pulse_core::rebuild_rag_index;
use pulse_core::related_context;
use pulse_core::remove_rag_docs;
use pulse_core::routes_from_saved_requests;
use pulse_core::run_agent;
use pulse_core::run_collection;
use pulse_core::run_http_tests;
use pulse_core::run_pre_request_script_with_env;
use pulse_core::search_facts;
use pulse_core::search_rag;
use pulse_core::secrets::{redact_json, secret_keys};
use pulse_core::simple_http::send_once;
use pulse_core::start_mock_server_with_delay;
use pulse_core::substitute_variables;
use pulse_core::summarize_graphql_schema;
use pulse_core::summarize_sse_events;
use pulse_core::to_http_payload;
use pulse_core::types::{ApiRequestDto, CollectionDto, EnvVariable, HttpRequestPayload, SavedRequestDto};
use pulse_core::unified_lines;
use pulse_core::upsert_fact;
use pulse_core::upsert_rag_docs;
use pulse_core::validate_graphql;
use pulse_core::validate_json_schema;
use pulse_core::vars::merge_variable_layers;
use pulse_core::vars::apply_mutations;
use pulse_core::workspace_fs::{
    append_agent_history, delete_request, is_mutating_method, list_pending, load_dotenv_secrets,
    load_workspace, read_agent_history, request_yaml_text, save_request, save_workspace,
    write_pending, GitWorkspacePayload,
};
use pulse_core::ws_close_code_label;
use pulse_core::AgentExecuteOptions;
use pulse_core::INTROSPECTION_QUERY;
use pulse_core::MemoryScope;
use pulse_core::MockRoute;
use pulse_core::RagDocument;
use pulse_core::SseCollectOptions;
use pulse_core::UpsertFactInput;
use serde_json::{json, Map, Value};
use std::path::Path;

pub(crate) async fn send_and_record(mut payload: HttpRequestPayload, request_meta: Value) -> Value {
    if let Ok(root) = workspace_root() {
        if let Ok(workspace) = load_workspace(&root) {
            payload.url = substitute_variables(&payload.url, &workspace.secrets);
            payload.body = substitute_variables(&payload.body, &workspace.secrets);
            if let Some(token) = payload.auth.bearer_token.as_mut() {
                *token = substitute_variables(token, &workspace.secrets);
            }
        }
    }
    match send_once(payload).await {
        Ok(response) => {
            let mut value = serde_json::to_value(&response).unwrap_or(Value::Null);
            if let Ok(root) = workspace_root() {
                if let Ok(workspace) = load_workspace(&root) {
                    redact_json(&mut value, &workspace.secrets);
                    let mut request_json = request_meta;
                    redact_json(&mut request_json, &workspace.secrets);
                    let _ = append_agent_history(
                        &root,
                        &json!({
                            "id": format!("hist_agent_{}", chrono_like_id()),
                            "sentAt": now_rfc3339(),
                            "source": "agent",
                            "request": request_json,
                            "response": {
                                "status": response.status,
                                "elapsedMs": response.elapsed_ms,
                                "sizeBytes": response.size_bytes
                            }
                        }),
                    );
                }
            }
            text(value.to_string(), false)
        }
        Err(error) => text(error, true),
    }
}

pub(crate) async fn dispatch_tool(name: &str, arguments: &Value) -> Value {
    match name {
        "pulse_agent" => {
            let input = arg_str(arguments, "input");
            let body = arg_str(arguments, "body");
            let document = arg_str(arguments, "document");
            let diff_left = arg_str(arguments, "diffLeft");
            let diff_right = arg_str(arguments, "diffRight");
            let workspace = arguments
                .get("workspace")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| workspace_root().ok());
            let history_limit = arguments
                .get("historyLimit")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize)
                .unwrap_or(15);
            let payload = http_payload_from_args(arguments).ok();
            let opts = AgentExecuteOptions {
                workspace_root: workspace.as_deref(),
                graphql_body: if body.is_empty() { None } else { Some(body.as_str()) },
                document: if document.is_empty() {
                    None
                } else {
                    Some(document.as_str())
                },
                diff_left: if diff_left.is_empty() {
                    None
                } else {
                    Some(diff_left.as_str())
                },
                diff_right: if diff_right.is_empty() {
                    None
                } else {
                    Some(diff_right.as_str())
                },
                http_payload: payload.as_ref(),
                history_limit,
                source: "mcp-agent",
                record_history: true,
            };
            match run_agent(&input, &opts) {
                Ok(result) => json_text(&serde_json::to_value(result).unwrap_or(json!({})), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_help" => {
            let mut catalog = Map::new();
            catalog.insert("tools".into(), tools());
            catalog.insert(
                "streamAndContractTools".into(),
                json!(STREAM_AND_CONTRACT_TOOLS),
            );
            catalog.insert("gitMemoryRagTools".into(), json!(GIT_MEMORY_RAG_TOOLS));
            catalog.insert(
                "prepareAndSnippetTools".into(),
                json!(PREPARE_AND_SNIPPET_TOOLS),
            );
            catalog.insert(
                "analyticsAndValidateTools".into(),
                json!(ANALYTICS_AND_VALIDATE_TOOLS),
            );
            catalog.insert(
                "workspaceEngineTools".into(),
                json!(WORKSPACE_ENGINE_TOOLS),
            );
            catalog.insert("prompts".into(), json!(list_prompts()));
            catalog.insert(
                "resources".into(),
                json!(workspace_root()
                    .map(|root| workspace_resources(&root))
                    .unwrap_or_default()),
            );
            json_text(&Value::Object(catalog), false)
        }
        "pulse_interpolate" => {
            let template = arg_str(arguments, "template");
            if template.is_empty() {
                return text("template is required", true);
            }
            let mut vars = extra_vars(arguments);
            if let Ok(root) = workspace_root() {
                if let Ok(payload) = load_workspace(&root) {
                    vars.extend(payload.secrets);
                }
            }
            text(substitute_variables(&template, &vars), false)
        }
        "pulse_workspace_list" => match workspace_root().and_then(|root| load_workspace(&root)) {
            Ok(payload) => json_text(&serde_json::to_value(&payload).unwrap_or(Value::Null), false),
            Err(error) => text(error, true),
        },
        "pulse_workspace_read" => {
            let id = arg_str(arguments, "id");
            match workspace_root().and_then(|root| load_workspace(&root)) {
                Ok(payload) => match find_saved(&payload, &id) {
                    Some(item) => json_text(&serde_json::to_value(item).unwrap_or(Value::Null), false),
                    None => text("Request not found", true),
                },
                Err(error) => text(error, true),
            }
        }
        "pulse_workspace_write" => {
            let root = match workspace_root() {
                Ok(root) => root,
                Err(error) => return text(error, true),
            };
            let group = arguments
                .get("groupName")
                .and_then(|v| v.as_str())
                .unwrap_or("collection");
            match serde_json::from_value::<SavedRequestDto>(
                arguments.get("saved").cloned().unwrap_or(Value::Null),
            ) {
                Ok(saved) => match save_request(&root, &saved, group) {
                    Ok(path) => text(path, false),
                    Err(error) => text(error, true),
                },
                Err(error) => text(error.to_string(), true),
            }
        }
        "pulse_workspace_send" => {
            let id = arg_str(arguments, "id");
            if id.is_empty() {
                return text("id is required", true);
            }
            let (root, payload) = match workspace_root().and_then(|root| {
                load_workspace(&root).map(|payload| (root, payload))
            }) {
                Ok(pair) => pair,
                Err(error) => return text(error, true),
            };
            let Some(saved) = find_saved(&payload, &id).cloned() else {
                return text(format!("Request not found: {id}"), true);
            };
            if is_mutating_method(&saved.request.method) && !confirmed(arguments) {
                let _ = write_pending(
                    &root,
                    &saved.id,
                    &json!({
                        "id": saved.id,
                        "method": saved.request.method,
                        "url": saved.request.url,
                        "source": "agent"
                    }),
                );
                return text(
                    "Mutating method requires confirm=true. Wrote .pulse/pending for desktop approval.",
                    true,
                );
            }
            let vars = merged_vars(&payload, &saved, arguments);
            let interpolated = interpolate_request(saved.request.clone(), &vars);
            let http = to_http_payload(&interpolated, Some(saved.id.clone()));
            send_and_record(
                http,
                json!({ "id": saved.id, "method": interpolated.method, "url": interpolated.url }),
            )
            .await
        }
        "pulse_workspace_envs" => match workspace_root().and_then(|root| load_workspace(&root)) {
            Ok(payload) => json_text(&serde_json::to_value(&payload.environments).unwrap_or(Value::Null), false),
            Err(error) => text(error, true),
        },
        "pulse_workspace_history" => {
            let limit = arguments.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            match workspace_root().and_then(|root| read_agent_history(&root)) {
                Ok(mut history) => {
                    if limit > 0 && history.len() > limit {
                        history = history.split_off(history.len() - limit);
                    }
                    json_text(&Value::Array(history), false)
                }
                Err(error) => text(error, true),
            }
        }
        "pulse_workspace_pending" => match workspace_root().and_then(|root| list_pending(&root)) {
            Ok(pending) => json_text(&json!(pending), false),
            Err(error) => text(error, true),
        },
        "pulse_workspace_search" => {
            let query = arg_str(arguments, "query").to_lowercase();
            match workspace_root().and_then(|root| load_workspace(&root)) {
                Ok(payload) => {
                    let hits: Vec<_> = payload
                        .collections
                        .iter()
                        .filter(|item| {
                            if query.is_empty() {
                                return true;
                            }
                            let haystack = format!(
                                "{} {} {} {} {}",
                                item.id,
                                item.name,
                                item.request.method,
                                item.request.url,
                                item.file_path.as_deref().unwrap_or("")
                            )
                            .to_lowercase();
                            haystack.contains(&query)
                        })
                        .cloned()
                        .collect();
                    json_text(&serde_json::to_value(hits).unwrap_or(Value::Null), false)
                }
                Err(error) => text(error, true),
            }
        }
        "pulse_workspace_delete" => {
            let id = arg_str(arguments, "id");
            if id.is_empty() {
                return text("id is required", true);
            }
            if !confirmed(arguments) {
                return text("Deleting a YAML request requires confirm=true", true);
            }
            match workspace_root().and_then(|root| delete_request(&root, &id)) {
                Ok(path) => json_text(&json!({ "deleted": path }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_workspace_status" => match workspace_root().and_then(|root| {
            load_workspace(&root).and_then(|payload| {
                let pending = list_pending(&root).unwrap_or_default().len();
                let history = read_agent_history(&root).unwrap_or_default().len();
                let secret_keys: Vec<String> = payload
                    .secrets
                    .iter()
                    .map(|item| {
                        item.key
                            .strip_prefix("secret.")
                            .unwrap_or(&item.key)
                            .to_string()
                    })
                    .collect();
                let memory = list_facts(&root, None).map(|f| f.len()).unwrap_or(0);
                let git = git_status(&root).ok();
                Ok(json!({
                    "root": payload.root,
                    "name": payload.name,
                    "requests": payload.collections.len(),
                    "environments": payload.environments.iter().map(|item| item.name.clone()).collect::<Vec<_>>(),
                    "pending": pending,
                    "history": history,
                    "memoryFacts": memory,
                    "secretKeys": secret_keys,
                    "git": git
                }))
            })
        }) {
            Ok(status) => json_text(&status, false),
            Err(error) => text(error, true),
        },
        "pulse_git_status" => match workspace_root().and_then(|root| git_status(&root)) {
            Ok(status) => json_text(&serde_json::to_value(status).unwrap_or(Value::Null), false),
            Err(error) => text(error, true),
        },
        "pulse_git_add" => {
            if !confirmed(arguments) {
                return text("git add requires confirm=true", true);
            }
            let paths: Vec<String> = arguments
                .get("paths")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            match workspace_root().and_then(|root| git_add(&root, &paths).map(|_| root)) {
                Ok(_) => text("ok", false),
                Err(error) => text(error, true),
            }
        },
        "pulse_git_commit" => {
            if !confirmed(arguments) {
                return text("git commit requires confirm=true", true);
            }
            let message = arg_str(arguments, "message");
            match workspace_root().and_then(|root| git_commit(&root, &message)) {
                Ok(out) => text(if out.is_empty() { "ok".into() } else { out }, false),
                Err(error) => text(error, true),
            }
        },
        "pulse_git_diff_stat" => match workspace_root().and_then(|root| git_diff_stat(&root)) {
            Ok(stat) => text(stat, false),
            Err(error) => text(error, true),
        },
        "pulse_memory_list" => {
            let scope = parse_memory_scope(&arg_str(arguments, "scope"));
            match workspace_root().and_then(|root| list_facts(&root, scope)) {
                Ok(facts) => json_text(&serde_json::to_value(facts).unwrap_or(Value::Null), false),
                Err(error) => text(error, true),
            }
        },
        "pulse_memory_get" => {
            let key = arg_str(arguments, "key");
            if key.is_empty() {
                return text("key is required", true);
            }
            let scope = parse_memory_scope(&arg_str(arguments, "scope"));
            match workspace_root().and_then(|root| get_fact(&root, &key, scope)) {
                Ok(Some(fact)) => {
                    json_text(&serde_json::to_value(fact).unwrap_or(Value::Null), false)
                }
                Ok(None) => text("Fact not found", true),
                Err(error) => text(error, true),
            }
        },
        "pulse_memory_search" => {
            let query = arg_str(arguments, "query");
            if query.is_empty() {
                return text("query is required", true);
            }
            match workspace_root().and_then(|root| search_facts(&root, &query)) {
                Ok(facts) => json_text(&serde_json::to_value(facts).unwrap_or(Value::Null), false),
                Err(error) => text(error, true),
            }
        },
        "pulse_memory_upsert" => {
            if !confirmed(arguments) {
                return text("memory upsert requires confirm=true", true);
            }
            let key = arg_str(arguments, "key");
            let value = arg_str(arguments, "value");
            let scope = parse_memory_scope(&arg_str(arguments, "scope")).unwrap_or(MemoryScope::Workspace);
            let tags: Vec<String> = arguments
                .get("tags")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let note = arguments.get("note").and_then(|v| v.as_str());
            let expires_at = arguments.get("expiresAt").and_then(|v| v.as_str());
            match workspace_root().and_then(|root| {
                upsert_fact(
                    &root,
                    UpsertFactInput {
                        key: &key,
                        value: &value,
                        scope,
                        source: "mcp",
                        tags,
                        note,
                        expires_at,
                    },
                )
            }) {
                Ok(fact) => json_text(&serde_json::to_value(fact).unwrap_or(Value::Null), false),
                Err(error) => text(error, true),
            }
        },
        "pulse_memory_delete" => {
            if !confirmed(arguments) {
                return text("memory delete requires confirm=true", true);
            }
            let key = arg_str(arguments, "key");
            if key.is_empty() {
                return text("key is required", true);
            }
            let scope = parse_memory_scope(&arg_str(arguments, "scope"));
            match workspace_root().and_then(|root| delete_fact(&root, &key, scope)) {
                Ok(true) => text("ok", false),
                Ok(false) => text("Fact not found", true),
                Err(error) => text(error, true),
            }
        },
        "pulse_rag_search" => {
            let query = arg_str(arguments, "query");
            if query.is_empty() {
                return text("query is required", true);
            }
            let limit = arguments
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(8) as usize;
            let as_markdown = arguments
                .get("markdown")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            match workspace_root().and_then(|root| search_rag(&root, &query, limit)) {
                Ok(hits) if as_markdown => text(format_rag_hits_markdown(&hits, &query), false),
                Ok(hits) => json_text(&serde_json::to_value(hits).unwrap_or(Value::Null), false),
                Err(error) => text(error, true),
            }
        },
        "pulse_rag_reindex" => match workspace_root().and_then(|root| {
            let payload = load_workspace(&root).ok();
            let extra: Vec<_> = payload
                .map(|p| {
                    p.collections
                        .iter()
                        .map(|item| {
                            (
                                item.id.clone(),
                                String::new(),
                                item.request.method.clone(),
                                item.name.clone(),
                                item.request.url.clone(),
                                None::<i64>,
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let docs = pulse_core::docs_from_request_rows(&extra);
            rebuild_rag_index(&root, &docs)
        }) {
            Ok(count) => json_text(&json!({ "documents": count }), false),
            Err(error) => text(error, true),
        },
        "pulse_rag_related" => {
            let seed = arg_str(arguments, "seed");
            if seed.is_empty() {
                return text("seed is required", true);
            }
            let limit = arguments
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(6) as usize;
            match workspace_root().map(|root| related_context(&root, &seed, limit)) {
                Ok(hits) => json_text(&serde_json::to_value(hits).unwrap_or(Value::Null), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_rag_prune" => {
            let older = arguments
                .get("olderThanDays")
                .and_then(|v| v.as_u64());
            let max_docs = arguments
                .get("maxDocs")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize);
            match workspace_root().and_then(|root| prune_rag_index(&root, older, max_docs)) {
                Ok(count) => json_text(&json!({ "documents": count }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_format_curl" => match http_payload_from_args(arguments) {
            Ok(payload) => text(payload_to_curl(&payload), false),
            Err(error) => text(error, true),
        },
        "pulse_snippet" => {
            let format = arg_str(arguments, "format");
            let format = if format.trim().is_empty() {
                "curl".to_string()
            } else {
                format
            };
            match http_payload_from_args(arguments)
                .and_then(|payload| generate_snippet(&payload, &format))
            {
                Ok(snippet) => text(snippet, false),
                Err(error) => text(error, true),
            }
        }
        "pulse_openapi_convert" => {
            let spec = match arguments.get("spec") {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                Some(value) => value.clone(),
                None => return text("spec is required", true),
            };
            let converted = openapi_convert(&spec);
            json_text(&converted, false)
        }
        "pulse_openapi_export" => {
            let Some(payload) = arguments.get("payload") else {
                return text("payload is required", true);
            };
            let exported = openapi_export_spec(payload);
            json_text(&exported, false)
        }
        "pulse_path_params" => {
            let url = arg_str(arguments, "url");
            if url.is_empty() {
                return text("url is required", true);
            }
            let params: Vec<EnvVariable> = arguments
                .get("params")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            text(apply_path_params(&url, &params), false)
        }
        "pulse_prepare" => {
            let Some(request_val) = arguments.get("request") else {
                return text("request is required", true);
            };
            let request: ApiRequestDto = match serde_json::from_value(request_val.clone()) {
                Ok(request) => request,
                Err(error) => return text(error.to_string(), true),
            };
            let vars: Vec<EnvVariable> = arguments
                .get("env")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let prepared = interpolate_request(request, &vars);
            let payload = to_http_payload(&prepared, None);
            json_text(
                &json!({ "request": prepared, "payload": payload }),
                false,
            )
        }
        "pulse_json_path" => {
            let Some(value) = arguments.get("value") else {
                return text("value is required", true);
            };
            let value = match value {
                Value::String(raw) => match serde_json::from_str::<Value>(raw) {
                    Ok(parsed) => parsed,
                    Err(_) => Value::String(raw.clone()),
                },
                other => other.clone(),
            };
            let path = arg_str(arguments, "path");
            if path.is_empty() {
                return text("path is required", true);
            }
            json_text(&json!(read_json_path(&value, &path)), false)
        }
        "pulse_pretty" => {
            let raw = arg_str(arguments, "raw");
            if raw.is_empty() {
                return text("raw is required", true);
            }
            text(pretty_any(&raw), false)
        }
        "pulse_unified_lines" => {
            let left = arg_str(arguments, "left");
            let right = arg_str(arguments, "right");
            if left.is_empty() && right.is_empty() {
                return text("left and right are required", true);
            }
            let rows = unified_lines(&left, &right);
            json_text(&serde_json::to_value(rows).unwrap_or(Value::Null), false)
        }
        "pulse_workspace_init" => {
            let root = arguments
                .get("workspace")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| workspace_root().ok());
            let Some(root) = root else {
                return text("PULSE_WORKSPACE is not set (or pass workspace)", true);
            };
            let name = arg_str(arguments, "name");
            let name = if name.is_empty() { "Pulse".into() } else { name };
            match init_workspace(&root, &name) {
                Ok(path) => json_text(&json!({ "path": path.to_string_lossy() }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_workspace_migrate" => {
            let root = arguments
                .get("workspace")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| workspace_root().ok());
            let Some(root) = root else {
                return text("PULSE_WORKSPACE is not set (or pass workspace)", true);
            };
            match migrate_pulse_json_dumps(&root) {
                Ok(migrated) => json_text(&json!({ "migrated": migrated }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_contract" => {
            if arguments.get("schema").is_some() && arguments.get("body").is_some() {
                let body = match arguments.get("body") {
                    Some(Value::String(text)) => text.clone(),
                    Some(other) => other.to_string(),
                    None => String::new(),
                };
                let schema = arguments.get("schema").cloned().unwrap_or(Value::Null);
                let report = compare_to_schema(&body, &schema);
                return json_text(&json!({ "ok": report.ok, "errors": report.errors }), false);
            }
            if arguments.get("previous").is_some() && arguments.get("current").is_some() {
                let previous = arguments.get("previous").cloned().unwrap_or(Value::Null);
                let current = arguments.get("current").cloned().unwrap_or(Value::Null);
                let errors = breaking_diff(&previous, &current);
                return json_text(&json!({ "ok": errors.is_empty(), "errors": errors }), false);
            }
            match workspace_root().and_then(|root| check_workspace(&root)) {
                Ok(report) => json_text(&json!({ "ok": report.ok, "errors": report.errors }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_schema" => {
            let body = match arguments.get("body") {
                Some(Value::String(text)) => text.clone(),
                Some(other) => other.to_string(),
                None => return text("body is required", true),
            };
            let Some(schema) = arguments.get("schema") else {
                return text("schema is required", true);
            };
            let report = compare_to_schema(&body, schema);
            json_text(&json!({ "ok": report.ok, "errors": report.errors }), !report.ok)
        }
        "pulse_diff" => {
            let Some(left) = arguments.get("left") else {
                return text("left is required", true);
            };
            let Some(right) = arguments.get("right") else {
                return text("right is required", true);
            };
            text(diff_compare(left, right), false)
        }
        "pulse_curl" => {
            let command = arg_str(arguments, "command");
            let command = if command.is_empty() {
                arg_str(arguments, "curl")
            } else {
                command
            };
            if command.trim().is_empty() {
                return text("command is required", true);
            }
            let payload = match curl_to_payload(&command) {
                Ok(payload) => payload,
                Err(error) => return text(error, true),
            };
            if arguments.get("send") == Some(&Value::Bool(true)) {
                if is_mutating_method(&payload.method) && !confirmed(arguments) {
                    return text(
                        format!(
                            "{} is mutating — pass confirm=true to send",
                            payload.method.to_uppercase()
                        ),
                        true,
                    );
                }
                match send_once(payload).await {
                    Ok(response) => {
                        json_text(&serde_json::to_value(response).unwrap_or(Value::Null), false)
                    }
                    Err(error) => text(error, true),
                }
            } else {
                json_text(&serde_json::to_value(payload).unwrap_or(Value::Null), false)
            }
        }
        "pulse_sse" => {
            let text_doc = arg_str(arguments, "text");
            if !text_doc.is_empty() {
                return match parse_sse_text(&text_doc) {
                    Ok(events) => {
                        let filter = arg_str(arguments, "event");
                        let events = if filter.trim().is_empty() {
                            events
                        } else {
                            pulse_core::filter_sse_events(&events, Some(&filter))
                                .into_iter()
                                .cloned()
                                .collect()
                        };
                        json_text(&serde_json::to_value(events).unwrap_or(Value::Null), false)
                    }
                    Err(error) => text(error, true),
                };
            }
            let url = arg_str(arguments, "url");
            if url.trim().is_empty() {
                return text("Provide url or text", true);
            }
            let headers = match arguments.get("headers") {
                Some(Value::Object(map)) => map
                    .iter()
                    .map(|(key, value)| (key.clone(), value_to_string(value)))
                    .collect(),
                _ => Vec::new(),
            };
            let options = SseCollectOptions {
                method: {
                    let method = arg_str(arguments, "method");
                    if method.is_empty() {
                        "GET".into()
                    } else {
                        method
                    }
                },
                headers,
                body: arguments
                    .get("body")
                    .map(value_to_string)
                    .filter(|item| !item.is_empty()),
                max_events: arguments
                    .get("maxEvents")
                    .and_then(|item| item.as_u64())
                    .unwrap_or(50) as usize,
                timeout_ms: arguments
                    .get("timeoutMs")
                    .and_then(|item| item.as_u64())
                    .unwrap_or(30_000),
                last_event_id: {
                    let id = arg_str(arguments, "lastEventId");
                    if id.is_empty() {
                        None
                    } else {
                        Some(id)
                    }
                },
                event_filter: {
                    let event = arg_str(arguments, "event");
                    if event.is_empty() {
                        None
                    } else {
                        Some(event)
                    }
                },
            };
            match collect_sse(&url, options).await {
                Ok(events) => json_text(&serde_json::to_value(events).unwrap_or(Value::Null), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_graphql_ws" => {
            let kind = arg_str(arguments, "kind");
            match kind.as_str() {
                "protocols" => text(GRAPHQL_WS_PROTOCOLS, false),
                "connection_init" | "init" => {
                    let payload = if let Some(raw) = arguments.get("payload") {
                        Some(raw.clone())
                    } else if let Some(auth) = arguments.get("auth") {
                        connection_init_payload_from_auth(
                            auth.get("authType").and_then(|v| v.as_str()).unwrap_or("none"),
                            auth.get("bearerToken").and_then(|v| v.as_str()),
                            auth.get("apiKeyKey").and_then(|v| v.as_str()),
                            auth.get("apiKeyValue").and_then(|v| v.as_str()),
                            auth.get("apiKeyIn").and_then(|v| v.as_str()),
                        )
                    } else if !arg_str(arguments, "bearerToken").is_empty() {
                        connection_init_payload_from_auth(
                            "bearer",
                            Some(&arg_str(arguments, "bearerToken")),
                            None,
                            None,
                            None,
                        )
                    } else {
                        None
                    };
                    text(connection_init(payload), false)
                }
                "subscribe" | "start" => {
                    let id = arg_str(arguments, "id");
                    let id = if id.is_empty() { "1".into() } else { id };
                    let query = arg_str(arguments, "query");
                    if query.is_empty() {
                        return text("subscribe requires query", true);
                    }
                    let variables = arguments.get("variables").cloned();
                    let operation = arg_str(arguments, "operationName");
                    let op = if operation.is_empty() {
                        None
                    } else {
                        Some(operation.as_str())
                    };
                    let frame = if kind == "start" {
                        gql_start(&id, &query, variables, op)
                    } else {
                        gql_subscribe(&id, &query, variables, op)
                    };
                    text(frame, false)
                }
                "complete" => {
                    let id = arg_str(arguments, "id");
                    let id = if id.is_empty() { "1".into() } else { id };
                    text(gql_complete(&id), false)
                }
                "stop" => {
                    let id = arg_str(arguments, "id");
                    let id = if id.is_empty() { "1".into() } else { id };
                    text(gql_stop(&id), false)
                }
                "ping" => text(gql_ping(arguments.get("payload").cloned()), false),
                "pong" => text(gql_pong(arguments.get("payload").cloned()), false),
                "parse" => {
                    let raw = arg_str(arguments, "text");
                    match parse_message(&raw) {
                        Some(msg) => json_text(&serde_json::to_value(msg).unwrap_or(Value::Null), false),
                        None => text("null", false),
                    }
                }
                _ => text(
                    "kind must be protocols|connection_init|subscribe|start|complete|stop|ping|pong|parse",
                    true,
                ),
            }
        }
        "pulse_graphql" => {
            let kind = arg_str(arguments, "kind");
            let kind = if kind.is_empty() {
                if !arg_str(arguments, "url").is_empty() {
                    "send".into()
                } else if arguments.get("body").is_some() {
                    "summarize".into()
                } else if arguments.get("document").is_some() {
                    "operations".into()
                } else {
                    "body".into()
                }
            } else {
                kind
            };
            match kind.as_str() {
                "introspection_query" => text(INTROSPECTION_QUERY, false),
                "body" => {
                    let query = {
                        let q = arg_str(arguments, "query");
                        if q.is_empty() {
                            arg_str(arguments, "graphqlQuery")
                        } else {
                            q
                        }
                    };
                    let variables_json = match arguments
                        .get("variables")
                        .or_else(|| arguments.get("graphqlVariables"))
                    {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => "{}".into(),
                    };
                    let operation = arg_str(arguments, "operationName");
                    match build_graphql_body_raw(
                        &query,
                        &variables_json,
                        if operation.is_empty() {
                            None
                        } else {
                            Some(operation.as_str())
                        },
                    ) {
                        Ok(body) => text(body, false),
                        Err(error) => text(error, true),
                    }
                }
                "summarize" => {
                    let body = match arguments.get("body") {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => return text("body is required for summarize", true),
                    };
                    match summarize_graphql_schema(&body) {
                        Some(summary) => {
                            json_text(&serde_json::to_value(summary).unwrap_or(Value::Null), false)
                        }
                        None => text("No GraphQL __schema found in body", true),
                    }
                }
                "examples" => {
                    let body = match arguments.get("body") {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => return text("body is required for examples", true),
                    };
                    let limit = arguments
                        .get("limit")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(8) as usize;
                    match summarize_graphql_schema(&body) {
                        Some(summary) => {
                            let examples = graphql_example_queries(&summary, limit);
                            json_text(&json!({ "examples": examples }), false)
                        }
                        None => text("No GraphQL __schema found in body", true),
                    }
                }
                "validate" => {
                    let query = {
                        let q = arg_str(arguments, "query");
                        if q.is_empty() {
                            arg_str(arguments, "graphqlQuery")
                        } else {
                            q
                        }
                    };
                    if query.trim().is_empty() {
                        return text("query is required for validate", true);
                    }
                    let variables_json = match arguments
                        .get("variables")
                        .or_else(|| arguments.get("graphqlVariables"))
                    {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => "{}".into(),
                    };
                    let operation = arg_str(arguments, "operationName");
                    match validate_graphql(
                        &query,
                        &variables_json,
                        if operation.is_empty() {
                            None
                        } else {
                            Some(operation.as_str())
                        },
                    ) {
                        None => json_text(&json!({ "ok": true }), false),
                        Some(error) => json_text(&json!({ "ok": false, "error": error }), true),
                    }
                }
                "errors" => {
                    let body = match arguments.get("body") {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => return text("body is required for errors", true),
                    };
                    json_text(
                        &json!({ "errorCount": graphql_response_error_count(&body) }),
                        false,
                    )
                }
                "format" => {
                    let body = match arguments.get("body") {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => return text("body is required for format", true),
                    };
                    text(format_graphql_response(&body), false)
                }
                "operations" => {
                    let document = arg_str(arguments, "document");
                    let document = if document.is_empty() {
                        arg_str(arguments, "query")
                    } else {
                        document
                    };
                    if document.trim().is_empty() {
                        return text("document (or query) is required", true);
                    }
                    json_text(
                        &serde_json::to_value(list_graphql_operations(&document))
                            .unwrap_or(Value::Null),
                        false,
                    )
                }
                "send" => {
                    let url = arg_str(arguments, "url");
                    if url.is_empty() {
                        return text("url is required", true);
                    }
                    let introspect = arguments.get("introspect") == Some(&Value::Bool(true));
                    let query = if introspect {
                        INTROSPECTION_QUERY.to_string()
                    } else {
                        let q = arg_str(arguments, "query");
                        if q.is_empty() {
                            arg_str(arguments, "graphqlQuery")
                        } else {
                            q
                        }
                    };
                    if query.trim().is_empty() {
                        return text("query (or introspect=true) is required", true);
                    }
                    let variables_json = match arguments
                        .get("variables")
                        .or_else(|| arguments.get("graphqlVariables"))
                    {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => "{}".into(),
                    };
                    let operation = arg_str(arguments, "operationName");
                    let body = match build_graphql_body_raw(
                        &query,
                        &variables_json,
                        if operation.is_empty() {
                            None
                        } else {
                            Some(operation.as_str())
                        },
                    ) {
                        Ok(body) => body,
                        Err(error) => return text(error, true),
                    };
                    let mut args = arguments.clone();
                    if let Some(obj) = args.as_object_mut() {
                        obj.insert("method".into(), Value::String("POST".into()));
                        obj.insert("bodyKind".into(), Value::String("graphql".into()));
                        obj.insert("body".into(), Value::String(body));
                        if obj.get("headers").is_none() {
                            obj.insert(
                                "headers".into(),
                                json!({ "Content-Type": "application/json" }),
                            );
                        }
                    }
                    let http = http_from_args(&args);
                    let response = send_and_record(http, json!({ "method": "POST", "url": url })).await;
                    if introspect {
                        if let Some(content) = response
                            .get("content")
                            .and_then(|items| items.as_array())
                            .and_then(|items| items.first())
                            .and_then(|item| item.get("text"))
                            .and_then(|text| text.as_str())
                        {
                            if let Ok(http_value) = serde_json::from_str::<Value>(content) {
                                let body = http_value
                                    .get("body")
                                    .and_then(|item| item.as_str())
                                    .unwrap_or(content);
                                if let Some(summary) = summarize_graphql_schema(body) {
                                    return json_text(
                                        &json!({
                                            "http": http_value,
                                            "schema": summary,
                                        }),
                                        false,
                                    );
                                }
                            }
                        }
                    }
                    response
                }
                other => text(format!("Unknown pulse_graphql kind: {other}"), true),
            }
        }
        "pulse_send" => {
            let method = arg_str(arguments, "method");
            let method = if method.is_empty() { "GET".into() } else { method };
            let url = arg_str(arguments, "url");
            if url.is_empty() {
                return text("url is required", true);
            }
            if is_mutating_method(&method) && !confirmed(arguments) {
                if let Ok(root) = workspace_root() {
                    let pending = json!({
                        "method": method,
                        "url": url,
                        "source": "agent",
                    });
                    let _ = write_pending(&root, "mutation", &pending);
                }
                return text(
                    "Mutating method requires confirm=true. Wrote .pulse/pending for desktop approval.",
                    true,
                );
            }
            let payload = http_from_args(arguments);
            send_and_record(payload, json!({ "method": method, "url": url })).await
        }
        "pulse_run_tests" => {
            let script = arg_str(arguments, "script");
            if script.is_empty() {
                return text("script is required", true);
            }
            match response_from_args(arguments) {
                Ok(response) => {
                    let result = run_http_tests(&script, &response);
                    json_text(&serde_json::to_value(result).unwrap_or(Value::Null), false)
                }
                Err(error) => text(error, true),
            }
        }
        "pulse_pre_request" => {
            let script = arg_str(arguments, "script");
            if script.is_empty() {
                return text("script is required", true);
            }
            let env = {
                let mut map = serde_json::Map::new();
                for item in extra_vars(arguments) {
                    map.insert(item.key, Value::String(item.value));
                }
                Value::Object(map)
            };
            let result = run_pre_request_script_with_env(&script, &env);
            json_text(&serde_json::to_value(result).unwrap_or(Value::Null), false)
        }
        "pulse_run_collection" => {
            let input = match collection_run_from_workspace(arguments) {
                Ok(input) => input,
                Err(error) => return text(error, true),
            };
            let mutating = input
                .requests
                .iter()
                .any(|item| is_mutating_method(&item.request.method));
            if mutating && !confirmed(arguments) {
                return text(
                    "Collection includes mutating methods — pass confirm=true to run.",
                    true,
                );
            }
            let result = run_collection(
                input,
                |payload| async move { send_once(payload).await },
                Some(|payloads: Vec<HttpRequestPayload>| async move {
                    let mut results = Vec::with_capacity(payloads.len());
                    for payload in payloads {
                        results.push(match send_once(payload).await {
                            Ok(response) => (Some(response), None),
                            Err(error) => (None, Some(error)),
                        });
                    }
                    results
                }),
            )
            .await;
            json_text(&serde_json::to_value(result).unwrap_or(Value::Null), false)
        }
        "pulse_openapi_list" => {
            let spec = match arguments.get("spec") {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                Some(value) => value.clone(),
                None => return text("spec is required", true),
            };
            let ops = list_operations(&spec);
            json_text(&serde_json::to_value(ops).unwrap_or(Value::Null), false)
        }
        "pulse_mock_start" => {
            let delay_ms = arguments
                .get("delayMs")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let routes: Result<Vec<MockRoute>, String> = if let Some(raw) = arguments.get("routes") {
                serde_json::from_value(raw.clone()).map_err(|error| error.to_string())
            } else {
                workspace_root().and_then(|root| {
                    load_workspace(&root).map(|payload| routes_from_saved_requests(&payload.collections))
                })
            };
            let routes = match routes {
                Ok(routes) if !routes.is_empty() => routes,
                Ok(_) => return text("No mock routes (save response examples first)", true),
                Err(error) => return text(error, true),
            };
            match start_mock_server_with_delay(routes, delay_ms).await {
                Ok(server) => {
                    let handle = server.handle.clone();
                    if let Ok(mut guard) = MOCK_STATE.lock() {
                        *guard = Some(server);
                    }
                    json_text(&serde_json::to_value(handle).unwrap_or(Value::Null), false)
                }
                Err(error) => text(error, true),
            }
        }
        "pulse_mock_stop" => {
            if let Ok(mut guard) = MOCK_STATE.lock() {
                if let Some(mut server) = guard.take() {
                    server.stop();
                }
            }
            text("ok", false)
        }
        "pulse_validate_schema" => {
            let instance = match arguments.get("body").or_else(|| arguments.get("instance")) {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                Some(value) => value.clone(),
                None => return text("body/instance is required", true),
            };
            let schema = match arguments.get("schema") {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                Some(value) => value.clone(),
                None => return text("schema is required", true),
            };
            let errors = validate_json_schema(&instance, &schema, "$");
            json_text(
                &json!({ "ok": errors.is_empty(), "errors": errors }),
                !errors.is_empty(),
            )
        }
        "pulse_json_assert" => {
            let assertions = match arguments.get("assertions") {
                Some(Value::String(raw)) => raw.clone(),
                Some(other) => other.to_string(),
                None => return text("assertions is required", true),
            };
            let response = match response_from_args(arguments) {
                Ok(response) => response,
                Err(error) => return text(error, true),
            };
            let result = run_json_assertions(&assertions, &response);
            json_text(&serde_json::to_value(result).unwrap_or(Value::Null), false)
        }
        "pulse_diff_report" => {
            let left = match arguments.get("a").or_else(|| arguments.get("left")) {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(_) => Value::String(raw.clone()),
                },
                Some(value) => value.clone(),
                None => return text("a/left is required", true),
            };
            let right = match arguments.get("b").or_else(|| arguments.get("right")) {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(_) => Value::String(raw.clone()),
                },
                Some(value) => value.clone(),
                None => return text("b/right is required", true),
            };
            json_text(&diff_compare_report(&left, &right), false)
        }
        "pulse_diff_paths" => {
            let left = match arguments.get("a").or_else(|| arguments.get("left")) {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                Some(value) => value.clone(),
                None => return text("a/left is required", true),
            };
            let right = match arguments.get("b").or_else(|| arguments.get("right")) {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                Some(value) => value.clone(),
                None => return text("b/right is required", true),
            };
            json_text(
                &serde_json::to_value(diff_path_changes(&left, &right)).unwrap_or(Value::Null),
                false,
            )
        }
        "pulse_sse_summarize" => {
            let text_doc = arg_str(arguments, "text");
            if text_doc.is_empty() {
                return text("text is required", true);
            }
            match parse_sse_text(&text_doc) {
                Ok(events) => json_text(&summarize_sse_events(&events), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_graphql_examples" => {
            let body = match arguments.get("body") {
                Some(Value::String(text)) => text.clone(),
                Some(other) => other.to_string(),
                None => return text("body is required (introspection JSON)", true),
            };
            let limit = arguments
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(8) as usize;
            match summarize_graphql_schema(&body) {
                Some(summary) => {
                    json_text(&json!({ "examples": graphql_example_queries(&summary, limit) }), false)
                }
                None => text("No GraphQL __schema found in body", true),
            }
        }
        "pulse_format_unified" => {
            let left = arg_str(arguments, "left");
            let right = arg_str(arguments, "right");
            if left.is_empty() && right.is_empty() {
                return text("left and right are required", true);
            }
            let context = arguments
                .get("context")
                .and_then(|v| v.as_u64())
                .unwrap_or(3) as usize;
            let rows = unified_lines(&left, &right);
            text(format_unified(&rows, context), false)
        }
        "pulse_memory_prune" => match workspace_root().and_then(|root| prune_expired_facts(&root)) {
            Ok(count) => json_text(&json!({ "pruned": count }), false),
            Err(error) => text(error, true),
        },
        "pulse_redact" => {
            let mut value = match arguments.get("value").or_else(|| arguments.get("json")) {
                Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                Some(value) => value.clone(),
                None => return text("value/json is required", true),
            };
            let mut secrets = Vec::new();
            if let Ok(root) = workspace_root() {
                if let Ok(workspace) = load_workspace(&root) {
                    secrets.extend(workspace.secrets);
                }
            }
            if let Some(env) = arguments.get("secrets").and_then(|v| v.as_object()) {
                for (key, item) in env {
                    secrets.push(EnvVariable {
                        id: key.clone(),
                        key: key.clone(),
                        value: value_to_string(item),
                        enabled: true,
                        secret: true,
                    });
                }
            }
            redact_json(&mut value, &secrets);
            json_text(&value, false)
        }
        "pulse_ws_close_label" => {
            let code = arguments
                .get("code")
                .and_then(|v| v.as_u64())
                .unwrap_or(1000) as u16;
            text(ws_close_code_label(code).to_string(), false)
        }
        "pulse_pending_write" => {
            if !confirmed(arguments) {
                return text("Writing pending requires confirm=true", true);
            }
            let id = arg_str(arguments, "id");
            let id = if id.is_empty() { "mutation".into() } else { id };
            let payload = arguments
                .get("payload")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match workspace_root().and_then(|root| write_pending(&root, &id, &payload)) {
                Ok(path) => json_text(&json!({ "path": path }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_graphql_validate" => {
            let query = arg_str(arguments, "query");
            if query.trim().is_empty() {
                return text("query is required", true);
            }
            let variables_json = match arguments.get("variables") {
                Some(Value::String(text)) => text.clone(),
                Some(other) => other.to_string(),
                None => "{}".into(),
            };
            let operation = arg_str(arguments, "operationName");
            match validate_graphql(
                &query,
                &variables_json,
                if operation.is_empty() {
                    None
                } else {
                    Some(operation.as_str())
                },
            ) {
                None => json_text(&json!({ "ok": true }), false),
                Some(error) => json_text(&json!({ "ok": false, "error": error }), true),
            }
        }
        "pulse_graphql_errors" => {
            let body = match arguments.get("body") {
                Some(Value::String(text)) => text.clone(),
                Some(other) => other.to_string(),
                None => return text("body is required", true),
            };
            json_text(
                &json!({ "errorCount": graphql_response_error_count(&body) }),
                false,
            )
        }
        "pulse_diff_raw" => {
            let left = arg_str(arguments, "left");
            let right = arg_str(arguments, "right");
            if left.is_empty() && right.is_empty() {
                return text("left and right are required", true);
            }
            let as_report = arguments.get("report") != Some(&Value::Bool(false));
            if as_report {
                json_text(&diff_compare_raw_report(&left, &right), false)
            } else {
                text(diff_compare_raw(&left, &right), false)
            }
        }
        "pulse_rag_upsert" => {
            if !confirmed(arguments) {
                return text("Upserting RAG docs requires confirm=true", true);
            }
            let mut docs: Vec<RagDocument> = Vec::new();
            if let Some(doc) = arguments.get("doc") {
                match serde_json::from_value::<RagDocument>(doc.clone()) {
                    Ok(doc) => docs.push(doc),
                    Err(error) => return text(error.to_string(), true),
                }
            }
            if let Some(Value::Array(items)) = arguments.get("docs") {
                for item in items {
                    match serde_json::from_value::<RagDocument>(item.clone()) {
                        Ok(doc) => docs.push(doc),
                        Err(error) => return text(error.to_string(), true),
                    }
                }
            }
            if docs.is_empty() {
                return text("doc or docs is required", true);
            }
            match workspace_root().and_then(|root| upsert_rag_docs(&root, &docs)) {
                Ok(count) => json_text(&json!({ "docs": count }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_rag_remove" => {
            if !confirmed(arguments) {
                return text("Removing RAG docs requires confirm=true", true);
            }
            let ids: Vec<String> = match arguments.get("ids") {
                Some(Value::Array(items)) => items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect(),
                Some(Value::String(raw)) => vec![raw.clone()],
                _ => return text("ids is required", true),
            };
            match workspace_root().and_then(|root| remove_rag_docs(&root, &ids)) {
                Ok(count) => json_text(&json!({ "docs": count }), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_rag_context" => {
            let query = arg_str(arguments, "query");
            if query.trim().is_empty() {
                return text("query is required", true);
            }
            let limit = arguments
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(6) as usize;
            match workspace_root().and_then(|root| search_rag(&root, &query, limit)) {
                Ok(hits) => text(format_rag_context_block(&hits), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_memory_markdown" => {
            let scope = parse_memory_scope(&arg_str(arguments, "scope"));
            let title = arg_str(arguments, "title");
            let title = if title.is_empty() { "Memory".into() } else { title };
            match workspace_root().and_then(|root| list_facts(&root, scope)) {
                Ok(facts) => text(format_facts_markdown(&facts, &title), false),
                Err(error) => text(error, true),
            }
        }
        "pulse_workspace_save" => {
            if !confirmed(arguments) {
                return text("Saving workspace requires confirm=true", true);
            }
            let Some(raw) = arguments.get("payload") else {
                return text("payload is required", true);
            };
            let payload: GitWorkspacePayload = match serde_json::from_value(raw.clone()) {
                Ok(payload) => payload,
                Err(error) => return text(error.to_string(), true),
            };
            match workspace_root().and_then(|root| save_workspace(&root, &payload)) {
                Ok(()) => text("ok", false),
                Err(error) => text(error, true),
            }
        }
        "pulse_workspace_export_openapi" => {
            match workspace_root().and_then(|root| load_workspace(&root)) {
                Ok(workspace) => {
                    let collection_id = arg_str(arguments, "collectionId");
                    let groups: Vec<_> = if collection_id.is_empty() {
                        workspace.collection_groups.clone()
                    } else {
                        workspace
                            .collection_groups
                            .iter()
                            .filter(|g| g.id == collection_id || g.name == collection_id)
                            .cloned()
                            .collect()
                    };
                    let group_ids: std::collections::HashSet<_> =
                        groups.iter().map(|g| g.id.clone()).collect();
                    let collections: Vec<_> = if collection_id.is_empty() {
                        workspace.collections.clone()
                    } else {
                        workspace
                            .collections
                            .iter()
                            .filter(|item| group_ids.contains(&item.collection_id))
                            .cloned()
                            .collect()
                    };
                    let dump = json!({
                        "collectionGroups": groups,
                        "collections": collections,
                    });
                    json_text(&openapi_export_spec(&dump), false)
                }
                Err(error) => text(error, true),
            }
        }
        "pulse_history_append" => {
            if !confirmed(arguments) {
                return text("Appending history requires confirm=true", true);
            }
            let Some(entry) = arguments.get("entry") else {
                return text("entry is required", true);
            };
            match workspace_root().and_then(|root| append_agent_history(&root, entry)) {
                Ok(()) => text("ok", false),
                Err(error) => text(error, true),
            }
        }
        "pulse_request_yaml" => {
            let saved = if let Some(raw) = arguments.get("request") {
                match serde_json::from_value::<SavedRequestDto>(raw.clone()) {
                    Ok(saved) => saved,
                    Err(error) => return text(error.to_string(), true),
                }
            } else {
                let id = arg_str(arguments, "id");
                if id.is_empty() {
                    return text("id or request is required", true);
                }
                match workspace_root().and_then(|root| {
                    let payload = load_workspace(&root)?;
                    find_saved(&payload, &id)
                        .cloned()
                        .ok_or_else(|| format!("Request not found: {id}"))
                }) {
                    Ok(saved) => saved,
                    Err(error) => return text(error, true),
                }
            };
            match request_yaml_text(&saved) {
                Ok(yaml) => text(yaml, false),
                Err(error) => text(error, true),
            }
        }
        "pulse_is_mutating" => {
            let method = arg_str(arguments, "method");
            if method.trim().is_empty() {
                return text("method is required", true);
            }
            json_text(
                &json!({ "method": method, "mutating": is_mutating_method(&method) }),
                false,
            )
        }
        "pulse_inherit" => {
            let Some(raw) = arguments.get("request") else {
                return text("request is required", true);
            };
            let request: ApiRequestDto = match serde_json::from_value(raw.clone()) {
                Ok(request) => request,
                Err(error) => return text(error.to_string(), true),
            };
            let folder = {
                let value = arg_str(arguments, "folder");
                if value.is_empty() {
                    None
                } else {
                    Some(value)
                }
            };
            let collection = if let Some(raw) = arguments.get("collection") {
                match serde_json::from_value::<CollectionDto>(raw.clone()) {
                    Ok(collection) => Some(collection),
                    Err(error) => return text(error.to_string(), true),
                }
            } else {
                let collection_id = arg_str(arguments, "collectionId");
                if collection_id.is_empty() {
                    None
                } else {
                    match workspace_root().and_then(|root| load_workspace(&root)) {
                        Ok(workspace) => workspace
                            .collection_groups
                            .into_iter()
                            .find(|g| g.id == collection_id || g.name == collection_id),
                        Err(error) => return text(error, true),
                    }
                }
            };
            let resolved = apply_request_inheritance(request, collection.as_ref(), folder.as_deref());
            json_text(&serde_json::to_value(resolved).unwrap_or(Value::Null), false)
        }
        "pulse_merge_vars" => {
            let mut layers: Vec<Vec<EnvVariable>> = Vec::new();
            if let Some(Value::Array(items)) = arguments.get("layers") {
                for item in items {
                    match serde_json::from_value::<Vec<EnvVariable>>(item.clone()) {
                        Ok(layer) => layers.push(layer),
                        Err(error) => return text(error.to_string(), true),
                    }
                }
            }
            let mut merged = merge_variable_layers(&layers);
            if let Some(Value::Object(map)) = arguments.get("mutations") {
                let mutations: Vec<(String, String)> = map
                    .iter()
                    .map(|(key, value)| (key.clone(), value_to_string(value)))
                    .collect();
                apply_mutations(&mut merged, &mutations);
            }
            json_text(&serde_json::to_value(merged).unwrap_or(Value::Null), false)
        }
        "pulse_secrets_keys" => match workspace_root() {
            Ok(root) => {
                let mut vars = load_dotenv_secrets(Path::new(&root));
                if let Ok(workspace) = load_workspace(&root) {
                    vars.extend(workspace.secrets);
                }
                json_text(&json!({ "keys": secret_keys(&vars) }), false)
            }
            Err(error) => text(error, true),
        },
        "pulse_parse_remember" => {
            let raw = arg_str(arguments, "raw");
            match parse_remember_pair(&raw) {
                Some((key, value)) => json_text(&json!({ "key": key, "value": value }), false),
                None => text("Could not parse key=value", true),
            }
        }
        _ => json!({
            "content": [{ "type": "text", "text": format!("Unknown tool: {name}") }],
            "isError": true
        }),
    }
}

