use crate::util::py_err;
use pulse_core::contract::check_workspace;
use pulse_core::{breaking_diff, compare_to_schema, pretty_any, read_json_path, unified_lines};
use pyo3::prelude::*;

#[pyfunction]
pub(crate) fn check_workspace_json(root: String) -> PyResult<String> {
    let report = check_workspace(&root).map_err(py_err)?;
    serde_json::to_string(&serde_json::json!({ "ok": report.ok, "errors": report.errors }))
        .map_err(py_err)
}

#[pyfunction]
pub(crate) fn compare_schema_json(body: String, schema_json: String) -> PyResult<String> {
    let schema: serde_json::Value = serde_json::from_str(&schema_json).map_err(py_err)?;
    let report = compare_to_schema(&body, &schema);
    serde_json::to_string(&serde_json::json!({ "ok": report.ok, "errors": report.errors }))
        .map_err(py_err)
}

#[pyfunction]
pub(crate) fn breaking_diff_json(previous_json: String, current_json: String) -> PyResult<String> {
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
pub(crate) fn diff_json(left_json: String, right_json: String) -> PyResult<String> {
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
pub(crate) fn pretty_any_json(raw: String) -> PyResult<String> {
    Ok(pretty_any(&raw))
}

#[pyfunction]
pub(crate) fn unified_lines_json(left: String, right: String) -> PyResult<String> {
    let rows = unified_lines(&left, &right);
    serde_json::to_string(&rows).map_err(py_err)
}

#[pyfunction]
pub(crate) fn read_json_path_json(value_json: String, path: String) -> PyResult<String> {
    let value: serde_json::Value = serde_json::from_str(&value_json).map_err(py_err)?;
    let found = read_json_path(&value, &path);
    serde_json::to_string(&found).map_err(py_err)
}
