use crate::level::Level;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub level: Level,
    pub target: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String, Value>,
    /// Unix epoch milliseconds.
    pub ts_ms: u64,
}

impl Record {
    pub fn new(level: Level, target: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            level,
            target: target.into(),
            message: message.into(),
            fields: Map::new(),
            ts_ms: now_ms(),
        }
    }

    pub fn with_field(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.fields.insert(key.into(), value.into());
        self
    }

    pub fn with_fields(mut self, fields: Map<String, Value>) -> Self {
        self.fields.extend(fields);
        self
    }

    /// Compact human line: `INF target · message key=value`
    pub fn format_pretty(&self) -> String {
        let mut line = format!("{} {} · {}", self.level.short(), self.target, self.message);
        if !self.fields.is_empty() {
            let extras: Vec<String> = self
                .fields
                .iter()
                .map(|(key, value)| match value {
                    Value::String(text) => format!("{key}={text}"),
                    other => format!("{key}={other}"),
                })
                .collect();
            line.push(' ');
            line.push_str(&extras.join(" "));
        }
        line
    }

    pub fn format_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| {
            format!(
                r#"{{"level":"{}","target":"{}","message":"{}"}}"#,
                self.level, self.target, self.message
            )
        })
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pretty_includes_fields() {
        let record = Record::new(Level::Info, "pulse.run", "started")
            .with_field("requests", json!(3));
        let pretty = record.format_pretty();
        assert!(pretty.contains("INF"));
        assert!(pretty.contains("requests=3"));
    }
}
