use crate::util::py_err;
use pulse_core::graphql::{
    build_body_raw as gql_build_body_raw, format_response as gql_format_response,
    list_operations as gql_list_operations, summarize_schema as gql_summarize_schema,
    validate as gql_validate, INTROSPECTION_QUERY,
};
use pulse_core::graphql_example_queries;
use pulse_core::graphql_ws::{
    complete as gql_complete, connection_init, connection_init_payload_from_auth, parse_message,
    ping as gql_ping, pong as gql_pong, start as gql_start, stop as gql_stop,
    subscribe as gql_subscribe, GRAPHQL_WS_PROTOCOLS,
};
use pyo3::prelude::*;

#[pyfunction]
#[pyo3(signature = (kind, id=None, query=None, variables_json=None, operation_name=None, payload_json=None, auth_json=None))]
pub(crate) fn graphql_ws_frame_json(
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
pub(crate) fn graphql_ws_parse_json(text: String) -> PyResult<String> {
    match parse_message(&text) {
        Some(msg) => serde_json::to_string(&msg).map_err(py_err),
        None => Ok("null".into()),
    }
}

#[pyfunction]
#[pyo3(signature = (query, variables_json=None, operation_name=None))]
pub(crate) fn graphql_build_body_json(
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
pub(crate) fn graphql_validate_json(
    query: String,
    variables_json: Option<String>,
    operation_name: Option<String>,
) -> PyResult<String> {
    let error = gql_validate(
        &query,
        variables_json.as_deref().unwrap_or("{}"),
        operation_name.as_deref(),
    );
    serde_json::to_string(&serde_json::json!({ "ok": error.is_none(), "error": error }))
        .map_err(py_err)
}

#[pyfunction]
pub(crate) fn graphql_format_response_json(body: String) -> PyResult<String> {
    Ok(gql_format_response(&body))
}

#[pyfunction]
pub(crate) fn graphql_summarize_schema_json(body: String) -> PyResult<String> {
    match gql_summarize_schema(&body) {
        Some(summary) => serde_json::to_string(&summary).map_err(py_err),
        None => Err(py_err("No GraphQL __schema found in body")),
    }
}

#[pyfunction]
pub(crate) fn graphql_list_operations_json(document: String) -> PyResult<String> {
    serde_json::to_string(&gql_list_operations(&document)).map_err(py_err)
}

#[pyfunction]
pub(crate) fn graphql_introspection_query() -> PyResult<String> {
    Ok(INTROSPECTION_QUERY.to_string())
}

#[pyfunction]
pub(crate) fn graphql_ws_protocols() -> PyResult<String> {
    Ok(GRAPHQL_WS_PROTOCOLS.to_string())
}

#[pyfunction]
#[pyo3(signature = (body, limit=None))]
pub(crate) fn graphql_example_queries_json(body: String, limit: Option<usize>) -> PyResult<String> {
    let summary = gql_summarize_schema(&body)
        .ok_or_else(|| py_err("Body is not a GraphQL introspection payload"))?;
    let queries = graphql_example_queries(&summary, limit.unwrap_or(12));
    serde_json::to_string(&queries).map_err(py_err)
}
