use crate::util::py_err;
use pulse_core::{
    append_agent_history, delete_fact, format_rag_hits_markdown, get_fact, list_facts,
    prune_rag_index, read_agent_history, rebuild_rag_index, related_context, search_facts,
    search_rag, upsert_fact, HttpRequestPayload, MemoryScope, UpsertFactInput,
};
use pyo3::prelude::*;

#[pyfunction]
pub(crate) fn route_agent_json(input: String) -> PyResult<String> {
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
pub(crate) fn run_agent_json(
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
pub(crate) fn agent_memory_list_json(workspace: String, scope: Option<String>) -> PyResult<String> {
    let scope = scope.as_deref().and_then(MemoryScope::parse);
    let facts = list_facts(&workspace, scope).map_err(py_err)?;
    serde_json::to_string(&facts).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, key, scope=None))]
pub(crate) fn agent_memory_get_json(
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
pub(crate) fn agent_memory_upsert_json(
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
pub(crate) fn agent_memory_delete_json(
    workspace: String,
    key: String,
    scope: Option<String>,
) -> PyResult<bool> {
    let scope = scope.as_deref().and_then(MemoryScope::parse);
    delete_fact(&workspace, &key, scope).map_err(py_err)
}

#[pyfunction]
pub(crate) fn agent_memory_search_json(workspace: String, query: String) -> PyResult<String> {
    let facts = search_facts(&workspace, &query).map_err(py_err)?;
    serde_json::to_string(&facts).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, query, limit=None))]
pub(crate) fn agent_rag_search_json(
    workspace: String,
    query: String,
    limit: Option<u32>,
) -> PyResult<String> {
    let hits = search_rag(&workspace, &query, limit.unwrap_or(8) as usize).map_err(py_err)?;
    serde_json::to_string(&hits).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, query, limit=None))]
pub(crate) fn agent_rag_search_markdown(
    workspace: String,
    query: String,
    limit: Option<u32>,
) -> PyResult<String> {
    let hits = search_rag(&workspace, &query, limit.unwrap_or(8) as usize).map_err(py_err)?;
    Ok(format_rag_hits_markdown(&hits, &query))
}

#[pyfunction]
pub(crate) fn agent_rag_reindex_json(workspace: String) -> PyResult<usize> {
    rebuild_rag_index(&workspace, &[]).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, seed, limit=None))]
pub(crate) fn agent_rag_related_json(
    workspace: String,
    seed: String,
    limit: Option<u32>,
) -> PyResult<String> {
    let hits = related_context(&workspace, &seed, limit.unwrap_or(5) as usize);
    serde_json::to_string(&hits).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (workspace, older_than_days=None, max_docs=None))]
pub(crate) fn agent_rag_prune_json(
    workspace: String,
    older_than_days: Option<u64>,
    max_docs: Option<usize>,
) -> PyResult<usize> {
    prune_rag_index(&workspace, older_than_days, max_docs).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (root, limit=None))]
pub(crate) fn read_agent_history_json(root: String, limit: Option<usize>) -> PyResult<String> {
    let mut entries = read_agent_history(&root).map_err(py_err)?;
    if let Some(max) = limit {
        if entries.len() > max {
            entries = entries.split_off(entries.len() - max);
        }
    }
    serde_json::to_string(&entries).map_err(py_err)
}

#[pyfunction]
pub(crate) fn append_agent_history_json(root: String, entry_json: String) -> PyResult<()> {
    let entry: serde_json::Value = serde_json::from_str(&entry_json).map_err(py_err)?;
    append_agent_history(&root, &entry).map_err(py_err)
}
