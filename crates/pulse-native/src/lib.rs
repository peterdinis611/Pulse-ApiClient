use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyAny;
use pyo3::types::PyModule;
use pulse_core::contract::check_workspace;
use pulse_core::graphql::{
    build_body_raw as gql_build_body_raw, format_response as gql_format_response,
    list_operations as gql_list_operations, summarize_schema as gql_summarize_schema,
    validate as gql_validate, INTROSPECTION_QUERY,
};
use pulse_core::graphql_ws::{
    complete as gql_complete, connection_init, connection_init_payload_from_auth, parse_message,
    ping as gql_ping, pong as gql_pong, start as gql_start, stop as gql_stop,
    subscribe as gql_subscribe, GRAPHQL_WS_PROTOCOLS,
};
use pulse_core::simple_http::send_once;
use pulse_core::workspace_fs::load_workspace;
use pulse_core::{
    append_agent_history, apply_path_params, breaking_diff, collect_sse, compare_to_schema,
    delete_fact, delete_request, filter_sse_events, format_rag_hits_markdown, get_fact, git_add,
    git_commit, git_diff_stat, git_status, graphql_example_queries, init_workspace,
    interpolate_request, is_mutating_method, list_facts, list_pending, migrate_pulse_json_dumps,
    parse_sse_text, pretty_any, prune_rag_index, read_agent_history, read_json_path,
    rebuild_rag_index, related_context, routes_from_saved_requests, run_collection_with_progress,
    run_http_tests, run_pre_request_script_with_env, save_workspace, search_facts, search_rag,
    start_mock_server_with_delay, substitute_variables, summarize_sse_events, to_http_payload,
    unified_lines, upsert_fact, write_pending, ApiRequestDto, CollectionRunInput, CollectionRunStep,
    EnvVariable, GitWorkspacePayload, HttpRequestPayload, HttpResponsePayload, MemoryScope,
    MockRoute, MockServer, SseCollectOptions, UpsertFactInput,
};
use std::sync::Mutex;

fn py_err(message: impl ToString) -> PyErr {
    PyRuntimeError::new_err(message.to_string())
}

struct MockHold {
    _runtime: tokio::runtime::Runtime,
    server: MockServer,
}

static MOCK_STATE: Mutex<Option<MockHold>> = Mutex::new(None);

fn progress_event(step: &CollectionRunStep, index: u32, total: u32) -> serde_json::Value {
    let failed = step.test_results.as_ref().map(|item| item.failed).unwrap_or(0);
    let status = if step.error.is_some() {
        "error"
    } else if failed > 0 {
        "fail"
    } else {
        "ok"
    };
    let ms = step
        .response
        .as_ref()
        .map(|item| item.total_ms.unwrap_or(item.elapsed_ms));
    serde_json::json!({
        "index": index,
        "total": total,
        "name": step.saved.name,
        "status": status,
        "ms": ms,
        "error": step.error,
        "failed": failed,
    })
}

#[pyfunction]
fn interpolate(template: String, env_json: String) -> PyResult<String> {
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&env_json).map_err(py_err)?;
    let variables: Vec<EnvVariable> = map
        .into_iter()
        .map(|(key, value)| EnvVariable {
            id: key.clone(),
            secret: key.starts_with("secret."),
            key,
            value: match value {
                serde_json::Value::String(text) => text,
                other => other.to_string(),
            },
            enabled: true,
        })
        .collect();
    Ok(substitute_variables(&template, &variables))
}

#[pyfunction]
fn run_tests(script: String, response_json: String) -> PyResult<String> {
    let response: HttpResponsePayload = serde_json::from_str(&response_json).map_err(py_err)?;
    let result = run_http_tests(&script, &response);
    serde_json::to_string(&result).map_err(py_err)
}

#[pyfunction]
fn run_pre_request(script: String, env_json: String) -> PyResult<String> {
    let env: serde_json::Value =
        serde_json::from_str(&env_json).unwrap_or_else(|_| serde_json::json!({}));
    let result = run_pre_request_script_with_env(&script, &env);
    serde_json::to_string(&result).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (input_json, on_progress=None))]
fn run_collection_json(
    py: Python<'_>,
    input_json: String,
    on_progress: Option<Py<PyAny>>,
) -> PyResult<String> {
    let input: CollectionRunInput = serde_json::from_str(&input_json).map_err(py_err)?;
    let runtime = tokio::runtime::Runtime::new().map_err(py_err)?;
    let result = py.allow_threads(|| {
        runtime.block_on(async {
            run_collection_with_progress(
                input,
                |payload| async move { send_once(payload).await },
                Some(|payloads: Vec<pulse_core::HttpRequestPayload>| async move {
                    let mut results = Vec::with_capacity(payloads.len());
                    for payload in payloads {
                        results.push(match send_once(payload).await {
                            Ok(response) => (Some(response), None),
                            Err(error) => (None, Some(error)),
                        });
                    }
                    results
                }),
                |step, index, total| {
                    let Some(callback) = on_progress.as_ref() else {
                        return;
                    };
                    let payload = progress_event(step, index, total).to_string();
                    let _ = Python::with_gil(|py| callback.call1(py, (payload,)));
                },
            )
            .await
        })
    });
    serde_json::to_string(&result).map_err(py_err)
}

#[pyfunction]
fn send_once_json(payload_json: String) -> PyResult<String> {
    let payload: HttpRequestPayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    let runtime = tokio::runtime::Runtime::new().map_err(py_err)?;
    let response = runtime.block_on(send_once(payload)).map_err(py_err)?;
    serde_json::to_string(&response).map_err(py_err)
}

#[pyfunction]
fn load_workspace_json(root: String) -> PyResult<String> {
    let payload = load_workspace(&root).map_err(py_err)?;
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
fn check_workspace_json(root: String) -> PyResult<String> {
    let report = check_workspace(&root).map_err(py_err)?;
    serde_json::to_string(&serde_json::json!({ "ok": report.ok, "errors": report.errors }))
        .map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (root, name=None))]
fn init_workspace_json(root: String, name: Option<String>) -> PyResult<String> {
    let path = init_workspace(&root, name.as_deref().unwrap_or("Pulse")).map_err(py_err)?;
    serde_json::to_string(&serde_json::json!({ "path": path.to_string_lossy() })).map_err(py_err)
}

#[pyfunction]
fn migrate_workspace_json(root: String) -> PyResult<String> {
    let migrated = migrate_pulse_json_dumps(&root).map_err(py_err)?;
    serde_json::to_string(&serde_json::json!({ "migrated": migrated })).map_err(py_err)
}

#[pyfunction]
fn parse_sse_json(text: String) -> PyResult<String> {
    let events = parse_sse_text(&text).map_err(py_err)?;
    serde_json::to_string(&events).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (url, method=None, headers_json=None, body=None, max_events=None, timeout_ms=None, last_event_id=None, event_filter=None))]
fn collect_sse_json(
    url: String,
    method: Option<String>,
    headers_json: Option<String>,
    body: Option<String>,
    max_events: Option<usize>,
    timeout_ms: Option<u64>,
    last_event_id: Option<String>,
    event_filter: Option<String>,
) -> PyResult<String> {
    let headers: Vec<(String, String)> = match headers_json.filter(|item| !item.trim().is_empty()) {
        Some(raw) => {
            let map: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(&raw).map_err(py_err)?;
            map.into_iter()
                .map(|(key, value)| {
                    (
                        key,
                        match value {
                            serde_json::Value::String(text) => text,
                            other => other.to_string(),
                        },
                    )
                })
                .collect()
        }
        None => Vec::new(),
    };
    let options = SseCollectOptions {
        method: method.unwrap_or_else(|| "GET".into()),
        headers,
        body,
        max_events: max_events.unwrap_or(50),
        timeout_ms: timeout_ms.unwrap_or(30_000),
        last_event_id,
        event_filter,
    };
    let runtime = tokio::runtime::Runtime::new().map_err(py_err)?;
    let events = runtime
        .block_on(collect_sse(&url, options))
        .map_err(py_err)?;
    serde_json::to_string(&events).map_err(py_err)
}

#[pyfunction]
fn compare_schema_json(body: String, schema_json: String) -> PyResult<String> {
    let schema: serde_json::Value = serde_json::from_str(&schema_json).map_err(py_err)?;
    let report = compare_to_schema(&body, &schema);
    serde_json::to_string(&serde_json::json!({ "ok": report.ok, "errors": report.errors }))
        .map_err(py_err)
}

#[pyfunction]
fn breaking_diff_json(previous_json: String, current_json: String) -> PyResult<String> {
    let previous: serde_json::Value = serde_json::from_str(&previous_json).map_err(py_err)?;
    let current: serde_json::Value = serde_json::from_str(&current_json).map_err(py_err)?;
    let errors = breaking_diff(&previous, &current);
    serde_json::to_string(&serde_json::json!({
        "ok": errors.is_empty(),
        "errors": errors,
    }))
    .map_err(py_err)
}

#[pyfunction]
fn diff_json(left_json: String, right_json: String) -> PyResult<String> {
    let left: serde_json::Value = serde_json::from_str(&left_json)
        .unwrap_or_else(|_| serde_json::Value::String(left_json.clone()));
    let right: serde_json::Value = serde_json::from_str(&right_json)
        .unwrap_or_else(|_| serde_json::Value::String(right_json.clone()));
    let report = if left.is_object() || left.is_array() || right.is_object() || right.is_array() {
        pulse_core::diff_compare_report(&left, &right)
    } else {
        pulse_core::diff_compare_raw_report(&left_json, &right_json)
    };
    serde_json::to_string(&report).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (kind, id=None, query=None, variables_json=None, operation_name=None, payload_json=None, auth_json=None))]
fn graphql_ws_frame_json(
    kind: String,
    id: Option<String>,
    query: Option<String>,
    variables_json: Option<String>,
    operation_name: Option<String>,
    payload_json: Option<String>,
    auth_json: Option<String>,
) -> PyResult<String> {
    let frame = match kind.as_str() {
        "connection_init" => {
            let payload = if let Some(raw) = payload_json.filter(|item| !item.trim().is_empty()) {
                Some(serde_json::from_str(&raw).map_err(py_err)?)
            } else if let Some(raw) = auth_json.filter(|item| !item.trim().is_empty()) {
                let auth: serde_json::Value = serde_json::from_str(&raw).map_err(py_err)?;
                connection_init_payload_from_auth(
                    auth.get("authType")
                        .and_then(|v| v.as_str())
                        .unwrap_or("none"),
                    auth.get("bearerToken").and_then(|v| v.as_str()),
                    auth.get("apiKeyKey").and_then(|v| v.as_str()),
                    auth.get("apiKeyValue").and_then(|v| v.as_str()),
                    auth.get("apiKeyIn").and_then(|v| v.as_str()),
                )
            } else {
                None
            };
            connection_init(payload)
        }
        "subscribe" | "start" => {
            let sid = id.ok_or_else(|| py_err("subscribe requires id"))?;
            let q = query.ok_or_else(|| py_err("subscribe requires query"))?;
            let variables = variables_json
                .filter(|item| !item.trim().is_empty())
                .map(|raw| serde_json::from_str(&raw))
                .transpose()
                .map_err(py_err)?;
            let op = operation_name.as_deref().filter(|item| !item.is_empty());
            if kind == "start" {
                gql_start(&sid, &q, variables, op)
            } else {
                gql_subscribe(&sid, &q, variables, op)
            }
        }
        "complete" => {
            let sid = id.ok_or_else(|| py_err("complete requires id"))?;
            gql_complete(&sid)
        }
        "stop" => {
            let sid = id.ok_or_else(|| py_err("stop requires id"))?;
            gql_stop(&sid)
        }
        "ping" => {
            let payload = payload_json
                .filter(|item| !item.trim().is_empty())
                .map(|raw| serde_json::from_str(&raw))
                .transpose()
                .map_err(py_err)?;
            gql_ping(payload)
        }
        "pong" => {
            let payload = payload_json
                .filter(|item| !item.trim().is_empty())
                .map(|raw| serde_json::from_str(&raw))
                .transpose()
                .map_err(py_err)?;
            gql_pong(payload)
        }
        other => return Err(py_err(format!("Unknown graphql-ws frame kind: {other}"))),
    };
    Ok(frame)
}

#[pyfunction]
fn graphql_ws_parse_json(text: String) -> PyResult<String> {
    match parse_message(&text) {
        Some(msg) => serde_json::to_string(&msg).map_err(py_err),
        None => Ok("null".into()),
    }
}

#[pyfunction]
#[pyo3(signature = (query, variables_json=None, operation_name=None))]
fn graphql_build_body_json(
    query: String,
    variables_json: Option<String>,
    operation_name: Option<String>,
) -> PyResult<String> {
    gql_build_body_raw(
        &query,
        variables_json.as_deref().unwrap_or("{}"),
        operation_name.as_deref(),
    )
    .map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (query, variables_json=None, operation_name=None))]
fn graphql_validate_json(
    query: String,
    variables_json: Option<String>,
    operation_name: Option<String>,
) -> PyResult<String> {
    let error = gql_validate(
        &query,
        variables_json.as_deref().unwrap_or("{}"),
        operation_name.as_deref(),
    );
    serde_json::to_string(&serde_json::json!({ "ok": error.is_none(), "error": error })).map_err(py_err)
}

#[pyfunction]
fn graphql_format_response_json(body: String) -> PyResult<String> {
    Ok(gql_format_response(&body))
}

#[pyfunction]
fn graphql_summarize_schema_json(body: String) -> PyResult<String> {
    match gql_summarize_schema(&body) {
        Some(summary) => serde_json::to_string(&summary).map_err(py_err),
        None => Err(py_err("No GraphQL __schema found in body")),
    }
}

#[pyfunction]
fn graphql_list_operations_json(document: String) -> PyResult<String> {
    serde_json::to_string(&gql_list_operations(&document)).map_err(py_err)
}

#[pyfunction]
fn graphql_introspection_query() -> PyResult<String> {
    Ok(INTROSPECTION_QUERY.to_string())
}

#[pyfunction]
fn graphql_ws_protocols() -> PyResult<String> {
    Ok(GRAPHQL_WS_PROTOCOLS.to_string())
}

#[pyfunction]
#[pyo3(signature = (routes_json=None, delay_ms=0, workspace=None))]
fn mock_start_json(
    routes_json: Option<String>,
    delay_ms: u64,
    workspace: Option<String>,
) -> PyResult<String> {
    let routes: Vec<MockRoute> =
        if let Some(raw) = routes_json.filter(|item| !item.trim().is_empty()) {
            serde_json::from_str(&raw).map_err(py_err)?
        } else if let Some(root) = workspace.filter(|item| !item.trim().is_empty()) {
            let payload = load_workspace(&root).map_err(py_err)?;
            routes_from_saved_requests(&payload.collections)
        } else {
            return Err(py_err("Provide routes_json or workspace"));
        };
    if routes.is_empty() {
        return Err(py_err("No mock routes (save response examples first)"));
    }
    let runtime = tokio::runtime::Runtime::new().map_err(py_err)?;
    let server = runtime
        .block_on(start_mock_server_with_delay(routes, delay_ms))
        .map_err(py_err)?;
    let handle = serde_json::to_string(&server.handle).map_err(py_err)?;
    let mut guard = MOCK_STATE.lock().map_err(|error| py_err(error.to_string()))?;
    *guard = Some(MockHold {
        _runtime: runtime,
        server,
    });
    Ok(handle)
}

#[pyfunction]
fn mock_stop() -> PyResult<()> {
    let mut guard = MOCK_STATE.lock().map_err(|error| py_err(error.to_string()))?;
    if let Some(mut hold) = guard.take() {
        hold.server.stop();
    }
    Ok(())
}

#[pyfunction]
fn parse_curl_json(command: String) -> PyResult<String> {
    let payload = pulse_core::curl_to_payload(&command).map_err(py_err)?;
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
fn validate_json_schema_json(instance_json: String, schema_json: String) -> PyResult<String> {
    let instance: serde_json::Value = serde_json::from_str(&instance_json).map_err(py_err)?;
    let schema: serde_json::Value = serde_json::from_str(&schema_json).map_err(py_err)?;
    let errors = pulse_core::validate_json_schema(&instance, &schema, "$");
    serde_json::to_string(&errors).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (payload_json, format="curl"))]
fn generate_snippet_json(payload_json: String, format: &str) -> PyResult<String> {
    let payload: HttpRequestPayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    pulse_core::generate_snippet(&payload, format).map_err(py_err)
}

#[pyfunction]
fn openapi_convert_json(spec_json: String) -> PyResult<String> {
    let spec: serde_json::Value = serde_json::from_str(&spec_json).map_err(py_err)?;
    let payload = pulse_core::openapi_convert(&spec);
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
fn openapi_export_json(payload_json: String) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&payload_json).map_err(py_err)?;
    let spec = pulse_core::openapi_export_spec(&payload);
    serde_json::to_string(&spec).map_err(py_err)
}

#[pyfunction]
fn openapi_list_json(spec_json: String) -> PyResult<String> {
    let spec: serde_json::Value = serde_json::from_str(&spec_json).map_err(py_err)?;
    let ops = pulse_core::openapi_list_operations(&spec);
    serde_json::to_string(&ops).map_err(py_err)
}

#[pyfunction]
fn route_agent_json(input: String) -> PyResult<String> {
    let intent = pulse_core::route_agent_input(&input);
    serde_json::to_string(&intent).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (
    input,
    workspace=None,
    body=None,
    history_limit=None,
    source=None,
    record_history=None,
    document=None,
    diff_left=None,
    diff_right=None,
    http_payload_json=None
))]
fn run_agent_json(
    input: String,
    workspace: Option<String>,
    body: Option<String>,
    history_limit: Option<usize>,
    source: Option<String>,
    record_history: Option<bool>,
    document: Option<String>,
    diff_left: Option<String>,
    diff_right: Option<String>,
    http_payload_json: Option<String>,
) -> PyResult<String> {
    let source_owned = source.unwrap_or_else(|| "cli-agent".into());
    let payload: Option<HttpRequestPayload> = match http_payload_json.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(serde_json::from_str(raw).map_err(py_err)?),
        _ => None,
    };
    let opts = pulse_core::AgentExecuteOptions {
        workspace_root: workspace.as_deref(),
        graphql_body: body.as_deref(),
        document: document.as_deref(),
        diff_left: diff_left.as_deref(),
        diff_right: diff_right.as_deref(),
        http_payload: payload.as_ref(),
        history_limit: history_limit.unwrap_or(15),
        source: &source_owned,
        record_history: record_history.unwrap_or(true),
    };
    let result = pulse_core::run_agent(&input, &opts).map_err(py_err)?;
    serde_json::to_string(&result).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, scope=None))]
fn agent_memory_list_json(workspace: String, scope: Option<String>) -> PyResult<String> {
    let scope = scope.as_deref().and_then(MemoryScope::parse);
    let facts = list_facts(&workspace, scope).map_err(py_err)?;
    serde_json::to_string(&facts).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, key, scope=None))]
fn agent_memory_get_json(
    workspace: String,
    key: String,
    scope: Option<String>,
) -> PyResult<String> {
    let scope = scope.as_deref().and_then(MemoryScope::parse);
    let fact = get_fact(&workspace, &key, scope).map_err(py_err)?;
    serde_json::to_string(&fact).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, key, value, scope=None, source=None, note=None))]
fn agent_memory_upsert_json(
    workspace: String,
    key: String,
    value: String,
    scope: Option<String>,
    source: Option<String>,
    note: Option<String>,
) -> PyResult<String> {
    let scope = MemoryScope::parse(scope.as_deref().unwrap_or("workspace"))
        .unwrap_or(MemoryScope::Workspace);
    let source_owned = source.unwrap_or_else(|| "cli".into());
    let fact = upsert_fact(
        &workspace,
        UpsertFactInput {
            key: &key,
            value: &value,
            scope,
            source: &source_owned,
            tags: Vec::new(),
            note: note.as_deref(),
            expires_at: None,
        },
    )
    .map_err(py_err)?;
    serde_json::to_string(&fact).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, key, scope=None))]
fn agent_memory_delete_json(
    workspace: String,
    key: String,
    scope: Option<String>,
) -> PyResult<bool> {
    let scope = scope.as_deref().and_then(MemoryScope::parse);
    delete_fact(&workspace, &key, scope).map_err(py_err)
}

#[pyfunction]
fn agent_memory_search_json(workspace: String, query: String) -> PyResult<String> {
    let facts = search_facts(&workspace, &query).map_err(py_err)?;
    serde_json::to_string(&facts).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, query, limit=None))]
fn agent_rag_search_json(
    workspace: String,
    query: String,
    limit: Option<u32>,
) -> PyResult<String> {
    let hits = search_rag(&workspace, &query, limit.unwrap_or(8) as usize).map_err(py_err)?;
    serde_json::to_string(&hits).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, query, limit=None))]
fn agent_rag_search_markdown(
    workspace: String,
    query: String,
    limit: Option<u32>,
) -> PyResult<String> {
    let hits = search_rag(&workspace, &query, limit.unwrap_or(8) as usize).map_err(py_err)?;
    Ok(format_rag_hits_markdown(&hits, &query))
}

#[pyfunction]
fn agent_rag_reindex_json(workspace: String) -> PyResult<usize> {
    rebuild_rag_index(&workspace, &[]).map_err(py_err)
}

#[pyfunction]
fn format_curl_json(payload_json: String) -> PyResult<String> {
    let payload: HttpRequestPayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    Ok(pulse_core::payload_to_curl(&payload))
}

#[pyfunction]
fn git_status_json(root: String) -> PyResult<String> {
    let status = git_status(&root).map_err(py_err)?;
    serde_json::to_string(&status).map_err(py_err)
}

#[pyfunction]
fn git_add_json(root: String, paths_json: String) -> PyResult<()> {
    let paths: Vec<String> = serde_json::from_str(&paths_json).map_err(py_err)?;
    git_add(&root, &paths).map_err(py_err)
}

#[pyfunction]
fn git_commit_json(root: String, message: String) -> PyResult<String> {
    git_commit(&root, &message).map_err(py_err)
}

#[pyfunction]
fn git_diff_stat_json(root: String) -> PyResult<String> {
    git_diff_stat(&root).map_err(py_err)
}

#[pyfunction]
fn list_pending_json(root: String) -> PyResult<String> {
    let pending = list_pending(&root).map_err(py_err)?;
    serde_json::to_string(&pending).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (root, limit=None))]
fn read_agent_history_json(root: String, limit: Option<usize>) -> PyResult<String> {
    let mut entries = read_agent_history(&root).map_err(py_err)?;
    if let Some(max) = limit {
        if entries.len() > max {
            entries = entries.split_off(entries.len() - max);
        }
    }
    serde_json::to_string(&entries).map_err(py_err)
}

#[pyfunction]
fn append_agent_history_json(root: String, entry_json: String) -> PyResult<()> {
    let entry: serde_json::Value = serde_json::from_str(&entry_json).map_err(py_err)?;
    append_agent_history(&root, &entry).map_err(py_err)
}

#[pyfunction]
fn apply_path_params_json(url: String, params_json: String) -> PyResult<String> {
    let params: Vec<EnvVariable> = serde_json::from_str(&params_json).map_err(py_err)?;
    Ok(apply_path_params(&url, &params))
}

#[pyfunction]
fn prepare_request_json(request_json: String, env_json: String) -> PyResult<String> {
    let request: ApiRequestDto = serde_json::from_str(&request_json).map_err(py_err)?;
    let variables: Vec<EnvVariable> = serde_json::from_str(&env_json).map_err(py_err)?;
    let prepared = interpolate_request(request, &variables);
    let payload = to_http_payload(&prepared, None);
    serde_json::to_string(&serde_json::json!({
        "request": prepared,
        "payload": payload,
    }))
    .map_err(py_err)
}

#[pyfunction]
fn pretty_any_json(raw: String) -> PyResult<String> {
    Ok(pretty_any(&raw))
}

#[pyfunction]
fn unified_lines_json(left: String, right: String) -> PyResult<String> {
    let rows = unified_lines(&left, &right);
    serde_json::to_string(&rows).map_err(py_err)
}

#[pyfunction]
fn read_json_path_json(value_json: String, path: String) -> PyResult<String> {
    let value: serde_json::Value = serde_json::from_str(&value_json).map_err(py_err)?;
    let found = read_json_path(&value, &path);
    serde_json::to_string(&found).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, seed, limit=None))]
fn agent_rag_related_json(workspace: String, seed: String, limit: Option<u32>) -> PyResult<String> {
    let hits = related_context(&workspace, &seed, limit.unwrap_or(5) as usize);
    serde_json::to_string(&hits).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, older_than_days=None, max_docs=None))]
fn agent_rag_prune_json(
    workspace: String,
    older_than_days: Option<u64>,
    max_docs: Option<usize>,
) -> PyResult<usize> {
    prune_rag_index(&workspace, older_than_days, max_docs).map_err(py_err)
}

#[pyfunction]
fn save_workspace_json(root: String, payload_json: String) -> PyResult<()> {
    let payload: GitWorkspacePayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    save_workspace(&root, &payload).map_err(py_err)
}

#[pyfunction]
fn delete_request_json(root: String, id: String) -> PyResult<String> {
    delete_request(&root, &id).map_err(py_err)
}

#[pyfunction]
fn write_pending_json(root: String, id: String, payload_json: String) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&payload_json).map_err(py_err)?;
    write_pending(&root, &id, &payload).map_err(py_err)
}

#[pyfunction]
fn is_mutating_method_json(method: String) -> PyResult<bool> {
    Ok(is_mutating_method(&method))
}

#[pyfunction]
#[pyo3(signature = (text, event=None))]
fn filter_sse_json(text: String, event: Option<String>) -> PyResult<String> {
    let events = parse_sse_text(&text).map_err(py_err)?;
    let filtered = filter_sse_events(&events, event.as_deref());
    let owned: Vec<_> = filtered.into_iter().cloned().collect();
    serde_json::to_string(&owned).map_err(py_err)
}

#[pyfunction]
fn summarize_sse_json(text: String) -> PyResult<String> {
    let events = parse_sse_text(&text).map_err(py_err)?;
    serde_json::to_string(&summarize_sse_events(&events)).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (body, limit=None))]
fn graphql_example_queries_json(body: String, limit: Option<usize>) -> PyResult<String> {
    let summary = gql_summarize_schema(&body)
        .ok_or_else(|| py_err("Body is not a GraphQL introspection payload"))?;
    let queries = graphql_example_queries(&summary, limit.unwrap_or(12));
    serde_json::to_string(&queries).map_err(py_err)
}

#[pyfunction]
fn har_to_pulse_json(har_json: String) -> PyResult<String> {
    let har: serde_json::Value = serde_json::from_str(&har_json).map_err(py_err)?;
    serde_json::to_string(&pulse_core::har_to_pulse(&har)).map_err(py_err)
}

#[pyfunction]
fn pulse_to_har_json(pulse_json: String) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&pulse_json).map_err(py_err)?;
    serde_json::to_string(&pulse_core::pulse_to_har(&payload)).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (result_json, suite_name=None))]
fn to_junit_xml(result_json: String, suite_name: Option<String>) -> PyResult<String> {
    let result: serde_json::Value = serde_json::from_str(&result_json).map_err(py_err)?;
    Ok(pulse_core::to_junit(&result, suite_name.as_deref()))
}

#[pyfunction]
fn summarize_run_json(result_json: String) -> PyResult<String> {
    let result: serde_json::Value = serde_json::from_str(&result_json).map_err(py_err)?;
    serde_json::to_string(&pulse_core::summarize_run_value(&result)).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (entries_json, top_n=None))]
fn summarize_history_json(entries_json: String, top_n: Option<usize>) -> PyResult<String> {
    let value = pulse_core::summarize_history_json(&entries_json, top_n).map_err(py_err)?;
    serde_json::to_string(&value).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (entries_json, top_n=None))]
fn summarize_history_markdown(entries_json: String, top_n: Option<usize>) -> PyResult<String> {
    let entries: Vec<serde_json::Value> = serde_json::from_str(&entries_json).map_err(py_err)?;
    let summary = pulse_core::summarize_history(&entries, top_n.unwrap_or(3));
    Ok(pulse_core::format_history_analytics_markdown(&summary))
}

#[pyfunction]
fn describe_grpc_json(url: String) -> PyResult<String> {
    serde_json::to_string(&pulse_core::describe_grpc_target(&url)).map_err(py_err)
}

#[pyfunction]
fn parse_grpc_trailers_json(raw: String) -> PyResult<String> {
    serde_json::to_string(&pulse_core::parse_grpc_trailers(&raw)).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (message_b64, compressed=false))]
fn encode_grpc_frame_b64(message_b64: String, compressed: bool) -> PyResult<String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let message = STANDARD.decode(message_b64.trim()).map_err(py_err)?;
    let frame = pulse_core::encode_grpc_frame(&message, compressed);
    Ok(STANDARD.encode(frame))
}

#[pyfunction]
fn decode_grpc_frames_b64(frame_b64: String) -> PyResult<String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let buffer = STANDARD.decode(frame_b64.trim()).map_err(py_err)?;
    let frames = pulse_core::decode_grpc_frames(&buffer).map_err(py_err)?;
    let payload: Vec<serde_json::Value> = frames
        .into_iter()
        .map(|frame| {
            serde_json::json!({
                "compressed": frame.compressed,
                "messageBase64": STANDARD.encode(frame.message),
                "length": frame.message.len(),
            })
        })
        .collect();
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
fn grpc_status_name_json(code: i32) -> PyResult<String> {
    Ok(pulse_core::grpc_status_name(code).to_string())
}

#[pyfunction]
#[pyo3(signature = (raw, format=None))]
fn import_collection_json(raw: String, format: Option<String>) -> PyResult<String> {
    let fmt = format
        .as_deref()
        .filter(|value| !value.is_empty() && *value != "auto")
        .or_else(|| pulse_core::detect_collection_format(&raw));
    let Some(fmt) = fmt else {
        return Err(py_err(
            "Could not detect collection format; pass format=postman|bruno|insomnia",
        ));
    };
    let payload = pulse_core::import_collection(&raw, fmt).map_err(py_err)?;
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
fn export_collection_json(pulse_json: String, format: String) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&pulse_json).map_err(py_err)?;
    pulse_core::export_collection(&payload, &format).map_err(py_err)
}

#[pymodule]
fn pulse_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(interpolate, m)?)?;
    m.add_function(wrap_pyfunction!(run_tests, m)?)?;
    m.add_function(wrap_pyfunction!(run_pre_request, m)?)?;
    m.add_function(wrap_pyfunction!(run_collection_json, m)?)?;
    m.add_function(wrap_pyfunction!(send_once_json, m)?)?;
    m.add_function(wrap_pyfunction!(load_workspace_json, m)?)?;
    m.add_function(wrap_pyfunction!(check_workspace_json, m)?)?;
    m.add_function(wrap_pyfunction!(init_workspace_json, m)?)?;
    m.add_function(wrap_pyfunction!(migrate_workspace_json, m)?)?;
    m.add_function(wrap_pyfunction!(parse_sse_json, m)?)?;
    m.add_function(wrap_pyfunction!(collect_sse_json, m)?)?;
    m.add_function(wrap_pyfunction!(compare_schema_json, m)?)?;
    m.add_function(wrap_pyfunction!(breaking_diff_json, m)?)?;
    m.add_function(wrap_pyfunction!(diff_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_ws_frame_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_ws_parse_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_ws_protocols, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_build_body_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_validate_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_format_response_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_summarize_schema_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_list_operations_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_introspection_query, m)?)?;
    m.add_function(wrap_pyfunction!(parse_curl_json, m)?)?;
    m.add_function(wrap_pyfunction!(format_curl_json, m)?)?;
    m.add_function(wrap_pyfunction!(validate_json_schema_json, m)?)?;
    m.add_function(wrap_pyfunction!(generate_snippet_json, m)?)?;
    m.add_function(wrap_pyfunction!(openapi_convert_json, m)?)?;
    m.add_function(wrap_pyfunction!(openapi_export_json, m)?)?;
    m.add_function(wrap_pyfunction!(openapi_list_json, m)?)?;
    m.add_function(wrap_pyfunction!(route_agent_json, m)?)?;
    m.add_function(wrap_pyfunction!(run_agent_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_memory_list_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_memory_get_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_memory_upsert_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_memory_delete_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_memory_search_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_rag_search_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_rag_search_markdown, m)?)?;
    m.add_function(wrap_pyfunction!(agent_rag_reindex_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_rag_related_json, m)?)?;
    m.add_function(wrap_pyfunction!(agent_rag_prune_json, m)?)?;
    m.add_function(wrap_pyfunction!(mock_start_json, m)?)?;
    m.add_function(wrap_pyfunction!(mock_stop, m)?)?;
    m.add_function(wrap_pyfunction!(git_status_json, m)?)?;
    m.add_function(wrap_pyfunction!(git_add_json, m)?)?;
    m.add_function(wrap_pyfunction!(git_commit_json, m)?)?;
    m.add_function(wrap_pyfunction!(git_diff_stat_json, m)?)?;
    m.add_function(wrap_pyfunction!(list_pending_json, m)?)?;
    m.add_function(wrap_pyfunction!(read_agent_history_json, m)?)?;
    m.add_function(wrap_pyfunction!(append_agent_history_json, m)?)?;
    m.add_function(wrap_pyfunction!(apply_path_params_json, m)?)?;
    m.add_function(wrap_pyfunction!(prepare_request_json, m)?)?;
    m.add_function(wrap_pyfunction!(pretty_any_json, m)?)?;
    m.add_function(wrap_pyfunction!(unified_lines_json, m)?)?;
    m.add_function(wrap_pyfunction!(read_json_path_json, m)?)?;
    m.add_function(wrap_pyfunction!(save_workspace_json, m)?)?;
    m.add_function(wrap_pyfunction!(delete_request_json, m)?)?;
    m.add_function(wrap_pyfunction!(write_pending_json, m)?)?;
    m.add_function(wrap_pyfunction!(is_mutating_method_json, m)?)?;
    m.add_function(wrap_pyfunction!(filter_sse_json, m)?)?;
    m.add_function(wrap_pyfunction!(summarize_sse_json, m)?)?;
    m.add_function(wrap_pyfunction!(graphql_example_queries_json, m)?)?;
    m.add_function(wrap_pyfunction!(har_to_pulse_json, m)?)?;
    m.add_function(wrap_pyfunction!(pulse_to_har_json, m)?)?;
    m.add_function(wrap_pyfunction!(to_junit_xml, m)?)?;
    m.add_function(wrap_pyfunction!(summarize_run_json, m)?)?;
    m.add_function(wrap_pyfunction!(summarize_history_json, m)?)?;
    m.add_function(wrap_pyfunction!(summarize_history_markdown, m)?)?;
    m.add_function(wrap_pyfunction!(describe_grpc_json, m)?)?;
    m.add_function(wrap_pyfunction!(parse_grpc_trailers_json, m)?)?;
    m.add_function(wrap_pyfunction!(encode_grpc_frame_b64, m)?)?;
    m.add_function(wrap_pyfunction!(decode_grpc_frames_b64, m)?)?;
    m.add_function(wrap_pyfunction!(grpc_status_name_json, m)?)?;
    m.add_function(wrap_pyfunction!(import_collection_json, m)?)?;
    m.add_function(wrap_pyfunction!(export_collection_json, m)?)?;
    Ok(())
}
