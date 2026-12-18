use crate::level::{parse_level_filter, Level};
use crate::record::Record;
use crate::sink::{Format, MemorySink, Sink, StderrSink};
use serde_json::{Map, Value};
use std::env;
use std::sync::{Arc, Mutex, OnceLock};

const DEFAULT_MEMORY_CAPACITY: usize = 500;

struct LoggerState {
    min_level: Option<Level>,
    sink: Arc<dyn Sink>,
    memory: MemorySink,
}

static LOGGER: OnceLock<Mutex<LoggerState>> = OnceLock::new();

fn default_state() -> LoggerState {
    let memory = MemorySink::new(DEFAULT_MEMORY_CAPACITY);
    let stderr: Arc<dyn Sink> = Arc::new(StderrSink {
        format: Format::Pretty,
    });
    let min_level = env::var("PULSE_LOG")
        .ok()
        .as_deref()
        .and_then(parse_level_filter)
        .or_else(|| env::var("RUST_LOG").ok().as_deref().and_then(parse_level_filter))
        .or(Some(Level::Info));
    LoggerState {
        min_level,
        sink: stderr,
        memory,
    }
}

fn with_logger<R>(f: impl FnOnce(&mut LoggerState) -> R) -> R {
    let lock = LOGGER.get_or_init(|| Mutex::new(default_state()));
    let mut guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}

/// Install / replace the global logger. Safe to call multiple times.
pub fn init(min_level: Option<Level>) {
    with_logger(|state| {
        state.min_level = min_level;
    });
}

/// Init from `PULSE_LOG` (preferred) or `RUST_LOG`, defaulting to `info`.
pub fn init_from_env() {
    let level = env::var("PULSE_LOG")
        .ok()
        .as_deref()
        .and_then(parse_level_filter)
        .or_else(|| env::var("RUST_LOG").ok().as_deref().and_then(parse_level_filter));
    // Explicit `off` → silent (still keep memory if already installed).
    if env::var("PULSE_LOG")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "none" | "silent"))
    {
        init(None);
        return;
    }
    init(level.or(Some(Level::Info)));
}

pub fn set_level(min_level: Option<Level>) {
    with_logger(|state| state.min_level = min_level);
}

pub fn current_level() -> Option<Level> {
    with_logger(|state| state.min_level)
}

/// Replace the output sink (memory ring buffer is always kept separately).
pub fn set_sink(sink: Arc<dyn Sink>) {
    with_logger(|state| {
        state.sink = sink;
    });
}

pub fn log(record: Record) {
    with_logger(|state| {
        // Always keep a ring buffer for tooling / MCP / desktop console.
        state.memory.write(&record);
        let Some(min) = state.min_level else {
            return;
        };
        if record.level < min {
            return;
        }
        state.sink.write(&record);
    });
}

pub fn log_message(level: Level, target: &str, message: impl Into<String>) {
    log(Record::new(level, target, message));
}

pub fn log_with_fields(
    level: Level,
    target: &str,
    message: impl Into<String>,
    fields: Map<String, Value>,
) {
    log(Record::new(level, target, message).with_fields(fields));
}

pub fn recent(limit: Option<usize>) -> Vec<Record> {
    with_logger(|state| {
        let mut records = state.memory.snapshot();
        if let Some(limit) = limit {
            if records.len() > limit {
                let skip = records.len() - limit;
                records = records.split_off(skip);
            }
        }
        records
    })
}

pub fn clear_recent() {
    with_logger(|state| state.memory.clear());
}

pub fn recent_json(limit: Option<usize>) -> Value {
    Value::Array(
        recent(limit)
            .into_iter()
            .filter_map(|record| serde_json::to_value(record).ok())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;
    use serde_json::json;

    #[test]
    fn filters_and_buffers() {
        init(Some(Level::Warn));
        clear_recent();
        log_message(Level::Info, "test", "buffered-only");
        log_with_fields(
            Level::Error,
            "test",
            "visible",
            Map::from_iter([("code".into(), json!(500))]),
        );
        // Memory keeps everything; stderr sink is filtered by level.
        let records = recent(None);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].message, "buffered-only");
        assert_eq!(records[1].message, "visible");
        assert_eq!(records[1].fields.get("code"), Some(&json!(500)));
        init(Some(Level::Info));
    }
}
