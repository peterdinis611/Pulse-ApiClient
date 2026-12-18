use crate::util::py_err;
use pyo3::prelude::*;
use serde_json::json;

#[pyfunction]
pub(crate) fn status_bucket_json(status: u16) -> PyResult<String> {
    Ok(pulse_core::http_status_bucket(status).to_string())
}

#[pyfunction]
pub(crate) fn is_failed_status_json(status: u16) -> PyResult<bool> {
    Ok(pulse_core::is_failed_status(status))
}

#[pyfunction]
pub(crate) fn content_type_mime_json(raw: String) -> PyResult<String> {
    Ok(pulse_core::content_type_mime(&raw).to_string())
}

#[pyfunction]
pub(crate) fn is_json_content_type_json(raw: String) -> PyResult<bool> {
    Ok(pulse_core::is_json_content_type(&raw))
}

#[pyfunction]
pub(crate) fn parse_retry_after_json(raw: String) -> PyResult<String> {
    let parsed = pulse_core::parse_retry_after(&raw);
    let value = match parsed {
        Some(pulse_core::RetryAfter::Delay(duration)) => json!({
            "kind": "delay",
            "secs": duration.as_secs(),
        }),
        Some(pulse_core::RetryAfter::At(at)) => {
            let secs = at
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            json!({ "kind": "at", "unix": secs })
        }
        None => json!(null),
    };
    serde_json::to_string(&value).map_err(py_err)
}

#[pyfunction]
pub(crate) fn parse_rate_limit_headers_json(headers_json: String) -> PyResult<String> {
    let headers: Vec<(String, String)> = serde_json::from_str(&headers_json).map_err(py_err)?;
    let pairs: Vec<(&str, &str)> = headers
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let info = pulse_core::parse_rate_limit_headers(pairs);
    serde_json::to_string(&pulse_core::rate_limit_to_json(&info)).map_err(py_err)
}

#[pyfunction]
pub(crate) fn is_safe_method_json(method: String) -> PyResult<bool> {
    Ok(pulse_core::is_safe_method(&method))
}
