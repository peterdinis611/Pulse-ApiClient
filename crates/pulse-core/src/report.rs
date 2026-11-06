//! Collection-run summaries (shared by bench / MCP last-run).

use serde_json::{json, Value};

use crate::collection_run::CollectionRunResult;

pub fn percentile(values: &[f64], pct: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut ordered = values.to_vec();
    ordered.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if ordered.len() == 1 {
        return ordered[0];
    }
    let rank = (ordered.len() - 1) as f64 * (pct / 100.0);
    let low = rank.floor() as usize;
    let high = (low + 1).min(ordered.len() - 1);
    let weight = rank - low as f64;
    ordered[low] * (1.0 - weight) + ordered[high] * weight
}

pub fn step_elapsed_ms(step: &Value) -> Option<f64> {
    let response = step.get("response")?;
    response
        .get("totalMs")
        .or_else(|| response.get("elapsedMs"))
        .and_then(|v| v.as_f64().or_else(|| v.as_u64().map(|n| n as f64)))
}

pub fn summarize_run_value(result: &Value) -> Value {
    let steps = result
        .get("steps")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let timings: Vec<f64> = steps.iter().filter_map(step_elapsed_ms).collect();
    let mut failures = Vec::new();
    let mut http_errors = 0u64;
    for step in &steps {
        let failed = step
            .pointer("/testResults/failed")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let error = step.get("error").and_then(|v| v.as_str());
        if error.is_some() {
            http_errors += 1;
        }
        if error.is_some() || failed > 0 {
            failures.push(json!({
                "name": step.pointer("/saved/name"),
                "error": error,
                "failed": failed,
            }));
        }
    }
    let mut slowest: Vec<Value> = steps
        .iter()
        .filter_map(|step| {
            let ms = step_elapsed_ms(step)?;
            Some(json!({
                "name": step.pointer("/saved/name"),
                "ms": ms,
            }))
        })
        .collect();
    slowest.sort_by(|a, b| {
        let am = a.get("ms").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let bm = b.get("ms").and_then(|v| v.as_f64()).unwrap_or(0.0);
        bm.partial_cmp(&am).unwrap_or(std::cmp::Ordering::Equal)
    });
    slowest.truncate(5);
    json!({
        "collection": result.get("collectionName"),
        "requests": steps.len(),
        "passed": result.get("passed").cloned().unwrap_or(json!(0)),
        "failed": result.get("failed").cloned().unwrap_or(json!(0)),
        "httpErrors": http_errors,
        "iterations": result.get("iterations").cloned().unwrap_or(json!(1)),
        "timing": {
            "count": timings.len(),
            "minMs": timings.iter().cloned().fold(f64::INFINITY, f64::min).min_if_empty(),
            "maxMs": timings.iter().cloned().fold(0.0_f64, f64::max),
            "meanMs": if timings.is_empty() {
                0.0
            } else {
                ((timings.iter().sum::<f64>() / timings.len() as f64) * 100.0).round() / 100.0
            },
            "p50Ms": (percentile(&timings, 50.0) * 100.0).round() / 100.0,
            "p95Ms": (percentile(&timings, 95.0) * 100.0).round() / 100.0,
            "p99Ms": (percentile(&timings, 99.0) * 100.0).round() / 100.0,
        },
        "slowest": slowest,
        "failures": failures,
    })
}

trait MinIfEmpty {
    fn min_if_empty(self) -> f64;
}

impl MinIfEmpty for f64 {
    fn min_if_empty(self) -> f64 {
        if self.is_finite() {
            self
        } else {
            0.0
        }
    }
}

pub fn summarize_run(result: &CollectionRunResult) -> Value {
    let value = serde_json::to_value(result).unwrap_or(Value::Null);
    summarize_run_value(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_basic() {
        assert_eq!(percentile(&[10.0, 20.0, 30.0, 40.0], 50.0), 25.0);
    }
}
