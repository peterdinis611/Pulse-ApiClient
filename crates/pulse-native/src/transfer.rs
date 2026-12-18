use crate::util::py_err;
use pyo3::prelude::*;

#[pyfunction]
pub(crate) fn har_to_pulse_json(har_json: String) -> PyResult<String> {
    let har: serde_json::Value = serde_json::from_str(&har_json).map_err(py_err)?;
    serde_json::to_string(&pulse_core::har_to_pulse(&har)).map_err(py_err)
}

#[pyfunction]
pub(crate) fn pulse_to_har_json(pulse_json: String) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&pulse_json).map_err(py_err)?;
    serde_json::to_string(&pulse_core::pulse_to_har(&payload)).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (result_json, suite_name=None))]
pub(crate) fn to_junit_xml(result_json: String, suite_name: Option<String>) -> PyResult<String> {
    let result: serde_json::Value = serde_json::from_str(&result_json).map_err(py_err)?;
    Ok(pulse_core::to_junit(&result, suite_name.as_deref()))
}

#[pyfunction]
pub(crate) fn summarize_run_json(result_json: String) -> PyResult<String> {
    let result: serde_json::Value = serde_json::from_str(&result_json).map_err(py_err)?;
    serde_json::to_string(&pulse_core::summarize_run_value(&result)).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (entries_json, top_n=None))]
pub(crate) fn summarize_history_json(
    entries_json: String,
    top_n: Option<usize>,
) -> PyResult<String> {
    let value = pulse_core::summarize_history_json(&entries_json, top_n).map_err(py_err)?;
    serde_json::to_string(&value).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (entries_json, top_n=None))]
pub(crate) fn summarize_history_markdown(
    entries_json: String,
    top_n: Option<usize>,
) -> PyResult<String> {
    let entries: Vec<serde_json::Value> = serde_json::from_str(&entries_json).map_err(py_err)?;
    let summary = pulse_core::summarize_history(&entries, top_n.unwrap_or(3));
    Ok(pulse_core::format_history_analytics_markdown(&summary))
}

#[pyfunction]
pub(crate) fn describe_grpc_json(url: String) -> PyResult<String> {
    serde_json::to_string(&pulse_core::describe_grpc_target(&url)).map_err(py_err)
}

#[pyfunction]
pub(crate) fn parse_grpc_trailers_json(raw: String) -> PyResult<String> {
    serde_json::to_string(&pulse_core::parse_grpc_trailers(&raw)).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (message_b64, compressed=false))]
pub(crate) fn encode_grpc_frame_b64(message_b64: String, compressed: bool) -> PyResult<String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let message = STANDARD.decode(message_b64.trim()).map_err(py_err)?;
    let frame = pulse_core::encode_grpc_frame(&message, compressed);
    Ok(STANDARD.encode(frame))
}

#[pyfunction]
pub(crate) fn decode_grpc_frames_b64(frame_b64: String) -> PyResult<String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let buffer = STANDARD.decode(frame_b64.trim()).map_err(py_err)?;
    let frames = pulse_core::decode_grpc_frames(&buffer).map_err(py_err)?;
    let payload: Vec<serde_json::Value> = frames
        .into_iter()
        .map(|frame| {
            let length = frame.message.len();
            serde_json::json!({
                "compressed": frame.compressed,
                "messageBase64": STANDARD.encode(frame.message),
                "length": length,
            })
        })
        .collect();
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
pub(crate) fn grpc_status_name_json(code: i32) -> PyResult<String> {
    Ok(pulse_core::grpc_status_name(code).to_string())
}

#[pyfunction]
#[pyo3(signature = (raw, format=None))]
pub(crate) fn import_collection_json(raw: String, format: Option<String>) -> PyResult<String> {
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
pub(crate) fn export_collection_json(pulse_json: String, format: String) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&pulse_json).map_err(py_err)?;
    pulse_core::export_collection(&payload, &format).map_err(py_err)
}

#[pyfunction]
pub(crate) fn openapi_convert_json(spec_json: String) -> PyResult<String> {
    let spec: serde_json::Value = serde_json::from_str(&spec_json).map_err(py_err)?;
    let payload = pulse_core::openapi_convert(&spec);
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
pub(crate) fn openapi_export_json(payload_json: String) -> PyResult<String> {
    let payload: serde_json::Value = serde_json::from_str(&payload_json).map_err(py_err)?;
    let spec = pulse_core::openapi_export_spec(&payload);
    serde_json::to_string(&spec).map_err(py_err)
}

#[pyfunction]
pub(crate) fn openapi_list_json(spec_json: String) -> PyResult<String> {
    let spec: serde_json::Value = serde_json::from_str(&spec_json).map_err(py_err)?;
    let ops = pulse_core::openapi_list_operations(&spec);
    serde_json::to_string(&ops).map_err(py_err)
}
