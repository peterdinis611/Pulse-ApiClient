use crate::util::py_err;
use pyo3::prelude::*;

#[pyfunction]
#[pyo3(signature = (level=None))]
pub(crate) fn log_init_json(level: Option<String>) -> PyResult<()> {
    match level.as_deref() {
        None => pulse_log::init_from_env(),
        Some(raw) if matches!(raw.trim().to_ascii_lowercase().as_str(), "off" | "none" | "silent") => {
            pulse_log::init(None);
        }
        Some(raw) => {
            let parsed = pulse_log::parse_level_filter(raw)
                .ok_or_else(|| py_err(format!("unknown log level: {raw}")))?;
            pulse_log::init(Some(parsed));
        }
    }
    Ok(())
}

#[pyfunction]
pub(crate) fn log_set_level_json(level: String) -> PyResult<()> {
    if matches!(level.trim().to_ascii_lowercase().as_str(), "off" | "none" | "silent") {
        pulse_log::set_level(None);
        return Ok(());
    }
    let parsed = pulse_log::parse_level_filter(&level)
        .ok_or_else(|| py_err(format!("unknown log level: {level}")))?;
    pulse_log::set_level(Some(parsed));
    Ok(())
}

#[pyfunction]
pub(crate) fn log_current_level_json() -> PyResult<String> {
    Ok(pulse_log::current_level()
        .map(|level| level.as_str().to_string())
        .unwrap_or_else(|| "off".into()))
}

#[pyfunction]
#[pyo3(signature = (level, target, message, fields_json=None))]
pub(crate) fn log_write_json(
    level: String,
    target: String,
    message: String,
    fields_json: Option<String>,
) -> PyResult<()> {
    let level = pulse_log::parse_level_filter(&level)
        .ok_or_else(|| py_err(format!("unknown log level: {level}")))?;
    let mut record = pulse_log::Record::new(level, target, message);
    if let Some(raw) = fields_json.filter(|item| !item.trim().is_empty()) {
        let map: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&raw).map_err(py_err)?;
        record = record.with_fields(map);
    }
    pulse_log::log(record);
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (limit=None))]
pub(crate) fn log_recent_json(limit: Option<usize>) -> PyResult<String> {
    serde_json::to_string(&pulse_log::recent_json(limit)).map_err(py_err)
}

#[pyfunction]
pub(crate) fn log_clear_json() -> PyResult<()> {
    pulse_log::clear_recent();
    Ok(())
}
