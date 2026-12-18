use crate::util::py_err;
use pulse_core::workspace_fs::load_workspace;
use pulse_core::{routes_from_saved_requests, start_mock_server_with_delay, MockRoute, MockServer};
use pyo3::prelude::*;
use std::sync::Mutex;

pub(crate) struct MockHold {
    pub(crate) _runtime: tokio::runtime::Runtime,
    pub(crate) server: MockServer,
}

pub(crate) static MOCK_STATE: Mutex<Option<MockHold>> = Mutex::new(None);

#[pyfunction]
#[pyo3(signature = (routes_json=None, delay_ms=0, workspace=None))]
pub(crate) fn mock_start_json(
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
    let mut guard = MOCK_STATE
        .lock()
        .map_err(|error| py_err(error.to_string()))?;
    *guard = Some(MockHold {
        _runtime: runtime,
        server,
    });
    Ok(handle)
}

#[pyfunction]
pub(crate) fn mock_stop() -> PyResult<()> {
    let mut guard = MOCK_STATE
        .lock()
        .map_err(|error| py_err(error.to_string()))?;
    if let Some(mut hold) = guard.take() {
        hold.server.stop();
    }
    Ok(())
}
