//! Latency / fail-rate summary over local history entries (Overview + CLI/MCP).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EndpointStat {
    pub key: String,
    pub method: String,
    pub path: String,
    pub count: usize,
    pub failures: usize,
    pub avg_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub latest_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusBucket {
    #[serde(rename = "2xx")]
    Ok2xx,
    #[serde(rename = "3xx")]
    Redirect3xx,
    #[serde(rename = "4xx")]
    Client4xx,
    #[serde(rename = "5xx")]
    Server5xx,
    Err,
}

impl StatusBucket {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok2xx => "2xx",
            Self::Redirect3xx => "3xx",
            Self::Client4xx => "4xx",
            Self::Server5xx => "5xx",
            Self::Err => "err",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeriesPoint {
    pub id: String,
    pub elapsed_ms: f64,
    pub failed: bool,
    pub status: u16,
    pub method: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryAnalytics {
    pub timed: usize,
    pub failures: usize,
    pub fail_rate: f64,
    pub avg_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub status_counts: HashMap<String, usize>,
    pub series: Vec<SeriesPoint>,
    pub slowest: Vec<EndpointStat>,
    pub most_failing: Vec<EndpointStat>,
}

#[derive(Debug, Deserialize)]
struct HistoryRequest {
    #[serde(default)]
    method: String,
    #[serde(default)]
    url: String,
}

#[derive(Debug, Deserialize)]
struct HistoryResponse {
    status: u16,
    #[serde(alias = "elapsedMs", alias = "elapsed_ms")]
    elapsed_ms: f64,
}

#[derive(Debug, Deserialize)]
struct HistoryEntryIn {
    id: String,
    request: HistoryRequest,
    response: Option<HistoryResponse>,
}

pub fn is_failed_status(status: u16) -> bool {
    status == 0 || status >= 400
}

pub fn status_bucket(status: u16) -> StatusBucket {
    if status == 0 || status < 100 {
        StatusBucket::Err
    } else if status < 300 {
        StatusBucket::Ok2xx
    } else if status < 400 {
        StatusBucket::Redirect3xx
    } else if status < 500 {
        StatusBucket::Client4xx
    } else {
        StatusBucket::Server5xx
    }
}

pub fn percentile(sorted: &[f64], pct: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((pct / 100.0) * sorted.len() as f64).ceil() as isize - 1;
    let index = rank.clamp(0, (sorted.len() - 1) as isize) as usize;
    sorted[index]
}

/// `GET host/path` without query string; keeps `{{var}}` templates intact.
pub fn endpoint_key(method: &str, url: &str) -> (String, String) {
    let bare = url.trim().split(['?', '#']).next().unwrap_or("").to_string();
    let path = if let Ok(parsed) = url::Url::parse(&bare) {
        let host = parsed.host_str().unwrap_or("");
        let pathname = parsed.path();
        if pathname == "/" {
            host.to_string()
        } else {
            format!("{host}{pathname}")
        }
    } else {
        bare
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .to_string()
    };
    let upper = method.to_uppercase();
    (format!("{upper} {path}"), path)
}

/// Drop a shared host prefix from paths when every path shares one host.
pub fn compact_endpoint_paths(paths: &[String]) -> HashMap<String, String> {
    let mut result = HashMap::new();
    if paths.is_empty() {
        return result;
    }
    let hosts: Vec<&str> = paths
        .iter()
        .map(|path| path.split('/').next().unwrap_or(path.as_str()))
        .collect();
    let host = hosts[0];
    let shared = !host.is_empty() && hosts.iter().all(|item| *item == host);
    for path in paths {
        if !shared {
            result.insert(path.clone(), path.clone());
            continue;
        }
        let rest = &path[host.len()..];
        let label = if rest.starts_with('/') {
            rest.to_string()
        } else if rest.is_empty() {
            "/".into()
        } else {
            rest.to_string()
        };
        result.insert(path.clone(), label);
    }
    result
}

fn average(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn empty_status_counts() -> HashMap<String, usize> {
    HashMap::from([
        ("2xx".into(), 0),
        ("3xx".into(), 0),
        ("4xx".into(), 0),
        ("5xx".into(), 0),
        ("err".into(), 0),
    ])
}

/// Latency / fail-rate summary over local history (newest-first input is fine).
pub fn summarize_history(entries: &[Value], top_n: usize) -> HistoryAnalytics {
    let parsed: Vec<HistoryEntryIn> = entries
        .iter()
        .filter_map(|value| serde_json::from_value(value.clone()).ok())
        .collect();
    summarize_history_entries(&parsed, top_n)
}

fn summarize_history_entries(entries: &[HistoryEntryIn], top_n: usize) -> HistoryAnalytics {
    let timed: Vec<&HistoryEntryIn> = entries.iter().filter(|entry| entry.response.is_some()).collect();
    let mut latencies: Vec<f64> = timed
        .iter()
        .filter_map(|entry| entry.response.as_ref().map(|r| r.elapsed_ms))
        .collect();
    latencies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let failures = timed
        .iter()
        .filter(|entry| {
            entry
                .response
                .as_ref()
                .is_some_and(|r| is_failed_status(r.status))
        })
        .count();

    let mut status_counts = empty_status_counts();
    for entry in &timed {
        if let Some(response) = &entry.response {
            let key = status_bucket(response.status).as_str().to_string();
            *status_counts.entry(key).or_insert(0) += 1;
        }
    }

    struct Group {
        method: String,
        path: String,
        ms: Vec<f64>,
        failures: usize,
        latest_id: String,
    }

    let mut groups: HashMap<String, Group> = HashMap::new();
    for entry in &timed {
        let response = entry.response.as_ref().unwrap();
        let (key, path) = endpoint_key(&entry.request.method, &entry.request.url);
        let group = groups.entry(key.clone()).or_insert_with(|| Group {
            method: entry.request.method.to_uppercase(),
            path,
            ms: Vec::new(),
            failures: 0,
            latest_id: entry.id.clone(),
        });
        if group.ms.is_empty() {
            group.latest_id = entry.id.clone();
        }
        group.ms.push(response.elapsed_ms);
        if is_failed_status(response.status) {
            group.failures += 1;
        }
    }

    let mut stats: Vec<EndpointStat> = groups
        .into_iter()
        .map(|(key, group)| {
            let mut sorted = group.ms.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            EndpointStat {
                key,
                method: group.method,
                path: group.path,
                count: group.ms.len(),
                failures: group.failures,
                avg_ms: average(&group.ms),
                p95_ms: percentile(&sorted, 95.0),
                max_ms: *sorted.last().unwrap_or(&0.0),
                latest_id: group.latest_id,
            }
        })
        .collect();

    let mut slowest = stats.clone();
    slowest.sort_by(|a, b| {
        b.p95_ms
            .partial_cmp(&a.p95_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.max_ms
                    .partial_cmp(&a.max_ms)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(b.count.cmp(&a.count))
    });
    slowest.truncate(top_n);

    let mut most_failing: Vec<EndpointStat> = stats.drain(..).filter(|item| item.failures > 0).collect();
    most_failing.sort_by(|a, b| {
        let ar = a.failures as f64 / a.count as f64;
        let br = b.failures as f64 / b.count as f64;
        br.partial_cmp(&ar)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.failures.cmp(&a.failures))
    });
    most_failing.truncate(top_n);

    let series: Vec<SeriesPoint> = timed
        .iter()
        .rev()
        .filter_map(|entry| {
            let response = entry.response.as_ref()?;
            let (_, path) = endpoint_key(&entry.request.method, &entry.request.url);
            Some(SeriesPoint {
                id: entry.id.clone(),
                elapsed_ms: response.elapsed_ms,
                failed: is_failed_status(response.status),
                status: response.status,
                method: entry.request.method.to_uppercase(),
                path,
            })
        })
        .collect();

    HistoryAnalytics {
        timed: timed.len(),
        failures,
        fail_rate: if timed.is_empty() {
            0.0
        } else {
            failures as f64 / timed.len() as f64
        },
        avg_ms: average(&latencies),
        p50_ms: percentile(&latencies, 50.0),
        p95_ms: percentile(&latencies, 95.0),
        max_ms: *latencies.last().unwrap_or(&0.0),
        status_counts,
        series,
        slowest,
        most_failing,
    }
}

/// JSON-friendly summary for CLI / MCP / PyO3.
pub fn summarize_history_json(entries_json: &str, top_n: Option<usize>) -> Result<Value, String> {
    let entries: Vec<Value> =
        serde_json::from_str(entries_json).map_err(|error| error.to_string())?;
    let summary = summarize_history(&entries, top_n.unwrap_or(3));
    serde_json::to_value(summary).map_err(|error| error.to_string())
}

pub fn format_ms(ms: f64) -> String {
    if ms >= 1000.0 {
        let precision = if ms >= 10_000.0 { 0 } else { 1 };
        format!("{:.precision$} s", ms / 1000.0, precision = precision)
    } else {
        format!("{} ms", ms.round() as i64)
    }
}

pub fn format_percent(ratio: f64) -> String {
    let digits = if ratio > 0.0 && ratio < 0.1 { 1 } else { 0 };
    format!("{:.digits$}%", ratio * 100.0, digits = digits)
}

/// Compact markdown block for CLI / agent output.
pub fn format_history_analytics_markdown(summary: &HistoryAnalytics) -> String {
    if summary.timed == 0 {
        return "No timed history yet.".into();
    }
    let mut lines = vec![
        format!(
            "**History** — last {} · fail {} · p50 {} · p95 {} · avg {}",
            summary.timed,
            format_percent(summary.fail_rate),
            format_ms(summary.p50_ms),
            format_ms(summary.p95_ms),
            format_ms(summary.avg_ms)
        ),
        String::new(),
    ];
    if !summary.slowest.is_empty() {
        lines.push("**Slowest (p95)**".into());
        for item in &summary.slowest {
            lines.push(format!(
                "- `{} {}` — {} ({} calls, avg {})",
                item.method,
                item.path,
                format_ms(item.p95_ms),
                item.count,
                format_ms(item.avg_ms)
            ));
        }
        lines.push(String::new());
    }
    if !summary.most_failing.is_empty() {
        lines.push("**Most failing**".into());
        for item in &summary.most_failing {
            lines.push(format!(
                "- `{} {}` — {}/{}",
                item.method, item.path, item.failures, item.count
            ));
        }
    }
    lines.join("\n").trim_end().to_string()
}

/// Empty summary helper used by tests / UI placeholders.
pub fn empty_analytics() -> HistoryAnalytics {
    HistoryAnalytics {
        timed: 0,
        failures: 0,
        fail_rate: 0.0,
        avg_ms: 0.0,
        p50_ms: 0.0,
        p95_ms: 0.0,
        max_ms: 0.0,
        status_counts: empty_status_counts(),
        series: vec![],
        slowest: vec![],
        most_failing: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(method: &str, url: &str, status: Option<u16>, elapsed_ms: f64) -> Value {
        let mut map = json!({
            "id": format!("{method}-{url}-{elapsed_ms}"),
            "request": { "method": method, "url": url },
        });
        if let Some(status) = status {
            map["response"] = json!({ "status": status, "elapsedMs": elapsed_ms });
        }
        map
    }

    #[test]
    fn empty_and_untimed() {
        let summary = summarize_history(&[entry("GET", "https://a.test/x", None, 0.0)], 3);
        assert_eq!(summary.timed, 0);
        assert_eq!(summary.fail_rate, 0.0);
        assert!(summary.slowest.is_empty());
    }

    #[test]
    fn computes_stats() {
        let entries = vec![
            entry("GET", "https://a.test/users?page=1", Some(200), 100.0),
            entry("GET", "https://a.test/users?page=2", Some(500), 300.0),
            entry("POST", "https://a.test/orders", Some(201), 50.0),
            entry("GET", "https://a.test/users", Some(404), 500.0),
        ];
        let summary = summarize_history(&entries, 3);
        assert_eq!(summary.timed, 4);
        assert_eq!(summary.failures, 2);
        assert_eq!(summary.fail_rate, 0.5);
        assert_eq!(summary.p50_ms, 100.0);
        assert_eq!(summary.p95_ms, 500.0);
        assert_eq!(summary.slowest[0].key, "GET a.test/users");
        assert_eq!(summary.slowest[0].count, 3);
        assert_eq!(summary.most_failing[0].failures, 2);
        assert_eq!(summary.series.len(), 4);
        assert_eq!(summary.status_counts.get("2xx"), Some(&2));
        assert_eq!(summary.status_counts.get("4xx"), Some(&1));
        assert_eq!(summary.status_counts.get("5xx"), Some(&1));
    }

    #[test]
    fn compact_shared_host() {
        let labels = compact_endpoint_paths(&[
            "wso2-t.rsd.cz/cde/person".into(),
            "wso2-t.rsd.cz/s-ciselniky/roles".into(),
        ]);
        assert_eq!(
            labels.get("wso2-t.rsd.cz/cde/person").map(String::as_str),
            Some("/cde/person")
        );
    }

    #[test]
    fn formats_helpers() {
        assert_eq!(format_ms(80.0), "80 ms");
        assert_eq!(format_ms(2400.0), "2.4 s");
        assert_eq!(format_percent(0.5), "50%");
        assert_eq!(endpoint_key("get", "https://a.test/").0, "GET a.test");
    }
}
