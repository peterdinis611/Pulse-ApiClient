use crate::util::py_err;
use pulse_core::{
    collect_sse, filter_sse_events, parse_sse_text, summarize_sse_events, SseCollectOptions,
};
use pyo3::prelude::*;

#[pyfunction]
pub(crate) fn parse_sse_json(text: String) -> PyResult<String> {
    let events = parse_sse_text(&text).map_err(py_err)?;
    serde_json::to_string(&events).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (url, method=None, headers_json=None, body=None, max_events=None, timeout_ms=None, last_event_id=None, event_filter=None))]
pub(crate) fn collect_sse_json(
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
#[pyo3(signature = (text, event=None))]
pub(crate) fn filter_sse_json(text: String, event: Option<String>) -> PyResult<String> {
    let events = parse_sse_text(&text).map_err(py_err)?;
    let filtered = filter_sse_events(&events, event.as_deref());
    let owned: Vec<_> = filtered.into_iter().cloned().collect();
    serde_json::to_string(&owned).map_err(py_err)
}

#[pyfunction]
pub(crate) fn summarize_sse_json(text: String) -> PyResult<String> {
    let events = parse_sse_text(&text).map_err(py_err)?;
    serde_json::to_string(&summarize_sse_events(&events)).map_err(py_err)
}
