use crate::record::Record;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Pretty,
    Json,
}

pub trait Sink: Send + Sync {
    fn write(&self, record: &Record);
}

/// Write to stderr (default for CLI / MCP so stdout stays clean for protocol).
pub struct StderrSink {
    pub format: Format,
}

impl Sink for StderrSink {
    fn write(&self, record: &Record) {
        let line = match self.format {
            Format::Pretty => record.format_pretty(),
            Format::Json => record.format_json(),
        };
        let mut err = io::stderr().lock();
        let _ = writeln!(err, "{line}");
    }
}

/// Write to stdout (useful for `pulse log` style tooling).
pub struct StdoutSink {
    pub format: Format,
}

impl Sink for StdoutSink {
    fn write(&self, record: &Record) {
        let line = match self.format {
            Format::Pretty => record.format_pretty(),
            Format::Json => record.format_json(),
        };
        let mut out = io::stdout().lock();
        let _ = writeln!(out, "{line}");
    }
}

/// Keep the last `capacity` records in memory (desktop console / MCP resource).
#[derive(Clone)]
pub struct MemorySink {
    inner: Arc<Mutex<MemoryInner>>,
}

struct MemoryInner {
    capacity: usize,
    records: Vec<Record>,
}

impl MemorySink {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(MemoryInner {
                capacity: capacity.max(1),
                records: Vec::new(),
            })),
        }
    }

    pub fn snapshot(&self) -> Vec<Record> {
        self.inner
            .lock()
            .map(|guard| guard.records.clone())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.records.clear();
        }
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.records.len()).unwrap_or(0)
    }
}

impl Sink for MemorySink {
    fn write(&self, record: &Record) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        if guard.records.len() >= guard.capacity {
            let overflow = guard.records.len() + 1 - guard.capacity;
            guard.records.drain(0..overflow);
        }
        guard.records.push(record.clone());
    }
}

/// Fan-out to multiple sinks.
pub struct MultiSink {
    sinks: Vec<Arc<dyn Sink>>,
}

impl MultiSink {
    pub fn new(sinks: Vec<Arc<dyn Sink>>) -> Self {
        Self { sinks }
    }
}

impl Sink for MultiSink {
    fn write(&self, record: &Record) {
        for sink in &self.sinks {
            sink.write(record);
        }
    }
}
