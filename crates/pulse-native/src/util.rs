use pulse_core::CollectionRunStep;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

pub(crate) fn py_err(message: impl ToString) -> PyErr {
    PyRuntimeError::new_err(message.to_string())
}

pub(crate) fn progress_event(
    step: &CollectionRunStep,
    index: u32,
    total: u32,
) -> serde_json::Value {
    let failed = step
        .test_results
        .as_ref()
        .map(|item| item.failed)
        .unwrap_or(0);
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
