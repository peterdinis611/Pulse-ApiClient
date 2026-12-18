use crate::util::py_err;
use pulse_core::workspace_fs::load_workspace;
use pulse_core::{
    delete_request, git_add, git_commit, git_diff_stat, git_status, init_workspace,
    is_mutating_method, list_pending, migrate_pulse_json_dumps, save_workspace, write_pending,
    GitWorkspacePayload,
};
use pyo3::prelude::*;

#[pyfunction]
pub(crate) fn load_workspace_json(root: String) -> PyResult<String> {
    let payload = load_workspace(&root).map_err(py_err)?;
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (root, name=None))]
pub(crate) fn init_workspace_json(root: String, name: Option<String>) -> PyResult<String> {
    let path = init_workspace(&root, name.as_deref().unwrap_or("Pulse")).map_err(py_err)?;
    serde_json::to_string(&serde_json::json!({ "path": path.to_string_lossy() })).map_err(py_err)
}

#[pyfunction]
pub(crate) fn migrate_workspace_json(root: String) -> PyResult<String> {
    let migrated = migrate_pulse_json_dumps(&root).map_err(py_err)?;
    serde_json::to_string(&serde_json::json!({ "migrated": migrated })).map_err(py_err)
}

#[pyfunction]
pub(crate) fn list_pending_json(root: String) -> PyResult<String> {
    let pending = list_pending(&root).map_err(py_err)?;
    serde_json::to_string(&pending).map_err(py_err)
}

#[pyfunction]
pub(crate) fn write_pending_json(
    root: String,
    id: String,
    payload_json: String,
) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&payload_json).map_err(py_err)?;
    write_pending(&root, &id, &payload).map_err(py_err)
}

#[pyfunction]
pub(crate) fn delete_request_json(root: String, id: String) -> PyResult<String> {
    delete_request(&root, &id).map_err(py_err)
}

#[pyfunction]
pub(crate) fn is_mutating_method_json(method: String) -> PyResult<bool> {
    Ok(is_mutating_method(&method))
}

#[pyfunction]
pub(crate) fn save_workspace_json(root: String, payload_json: String) -> PyResult<()> {
    let payload: GitWorkspacePayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    save_workspace(&root, &payload).map_err(py_err)
}

#[pyfunction]
pub(crate) fn git_status_json(root: String) -> PyResult<String> {
    let status = git_status(&root).map_err(py_err)?;
    serde_json::to_string(&status).map_err(py_err)
}

#[pyfunction]
pub(crate) fn git_add_json(root: String, paths_json: String) -> PyResult<()> {
    let paths: Vec<String> = serde_json::from_str(&paths_json).map_err(py_err)?;
    git_add(&root, &paths).map_err(py_err)
}

#[pyfunction]
pub(crate) fn git_commit_json(root: String, message: String) -> PyResult<String> {
    git_commit(&root, &message).map_err(py_err)
}

#[pyfunction]
pub(crate) fn git_diff_stat_json(root: String) -> PyResult<String> {
    git_diff_stat(&root).map_err(py_err)
}
