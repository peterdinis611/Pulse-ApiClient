use crate::util::{progress_event, py_err};
use pulse_core::simple_http::send_once;
use pulse_core::{
    apply_path_params, interpolate_request, run_collection_with_progress, run_http_tests,
    run_pre_request_script_with_env, substitute_variables, to_http_payload, ApiRequestDto,
    CollectionRunInput, EnvVariable, HttpRequestPayload, HttpResponsePayload,
};
use pyo3::prelude::*;
use pyo3::types::PyAny;

#[pyfunction]
pub(crate) fn interpolate(template: String, env_json: String) -> PyResult<String> {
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
pub(crate) fn run_tests(script: String, response_json: String) -> PyResult<String> {
    let response: HttpResponsePayload = serde_json::from_str(&response_json).map_err(py_err)?;
    let result = run_http_tests(&script, &response);
    serde_json::to_string(&result).map_err(py_err)
}

#[pyfunction]
pub(crate) fn run_pre_request(script: String, env_json: String) -> PyResult<String> {
    let env: serde_json::Value =
        serde_json::from_str(&env_json).unwrap_or_else(|_| serde_json::json!({}));
    let result = run_pre_request_script_with_env(&script, &env);
    serde_json::to_string(&result).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (input_json, on_progress=None))]
pub(crate) fn run_collection_json(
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
pub(crate) fn send_once_json(payload_json: String) -> PyResult<String> {
    let payload: HttpRequestPayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    let runtime = tokio::runtime::Runtime::new().map_err(py_err)?;
    let response = runtime.block_on(send_once(payload)).map_err(py_err)?;
    serde_json::to_string(&response).map_err(py_err)
}

#[pyfunction]
pub(crate) fn prepare_request_json(request_json: String, env_json: String) -> PyResult<String> {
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
pub(crate) fn apply_path_params_json(url: String, params_json: String) -> PyResult<String> {
    let params: Vec<EnvVariable> = serde_json::from_str(&params_json).map_err(py_err)?;
    Ok(apply_path_params(&url, &params))
}

#[pyfunction]
pub(crate) fn parse_curl_json(command: String) -> PyResult<String> {
    let payload = pulse_core::curl_to_payload(&command).map_err(py_err)?;
    serde_json::to_string(&payload).map_err(py_err)
}

#[pyfunction]
pub(crate) fn format_curl_json(payload_json: String) -> PyResult<String> {
    let payload: HttpRequestPayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    Ok(pulse_core::payload_to_curl(&payload))
}

#[pyfunction]
#[pyo3(signature = (payload_json, format="curl"))]
pub(crate) fn generate_snippet_json(payload_json: String, format: &str) -> PyResult<String> {
    let payload: HttpRequestPayload = serde_json::from_str(&payload_json).map_err(py_err)?;
    pulse_core::generate_snippet(&payload, format).map_err(py_err)
}

#[pyfunction]
pub(crate) fn validate_json_schema_json(
    instance_json: String,
    schema_json: String,
) -> PyResult<String> {
    let instance: serde_json::Value = serde_json::from_str(&instance_json).map_err(py_err)?;
    let schema: serde_json::Value = serde_json::from_str(&schema_json).map_err(py_err)?;
    let errors = pulse_core::validate_json_schema(&instance, &schema, "$");
    serde_json::to_string(&errors).map_err(py_err)
}
