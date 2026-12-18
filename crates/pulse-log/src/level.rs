use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Log severity. Ordered from most to least verbose for filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Trace => "TRC",
            Self::Debug => "DBG",
            Self::Info => "INF",
            Self::Warn => "WRN",
            Self::Error => "ERR",
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Level {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "trace" | "trc" => Ok(Self::Trace),
            "debug" | "dbg" => Ok(Self::Debug),
            "info" | "inf" => Ok(Self::Info),
            "warn" | "warning" | "wrn" => Ok(Self::Warn),
            "error" | "err" => Ok(Self::Error),
            "off" | "none" | "silent" => Err("off".into()),
            other => Err(format!("unknown log level: {other}")),
        }
    }
}

/// Parse `PULSE_LOG` / `RUST_LOG`-style values (`info`, `debug`, `off`).
pub fn parse_level_filter(raw: &str) -> Option<Level> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "off" | "none" | "silent"
    ) {
        return None;
    }
    // Take the last token after commas / modules: `pulse=debug,info`
    let token = trimmed
        .split(',')
        .last()
        .unwrap_or(trimmed)
        .split('=')
        .last()
        .unwrap_or(trimmed)
        .trim();
    Level::from_str(token).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordering() {
        assert!(Level::Trace < Level::Debug);
        assert!(Level::Warn < Level::Error);
    }

    #[test]
    fn parse_filter() {
        assert_eq!(parse_level_filter("info"), Some(Level::Info));
        assert_eq!(parse_level_filter("pulse=debug"), Some(Level::Debug));
        assert_eq!(parse_level_filter("off"), None);
    }
}
