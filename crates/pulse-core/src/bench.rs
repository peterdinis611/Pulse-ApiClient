//! Collection bench: repeat runs + compare against baseline / budget.

use serde_json::{json, Map, Value};

use crate::report::{percentile, step_elapsed_ms, summarize_run_value};

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn stddev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let m = mean(values);
    let variance = values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
    variance.sqrt()
}

fn timing_block(all_ms: &[f64]) -> Value {
    json!({
        "count": all_ms.len(),
        "minMs": all_ms.iter().cloned().fold(f64::INFINITY, f64::min).min_if_empty(),
        "maxMs": all_ms.iter().cloned().fold(0.0_f64, f64::max),
        "meanMs": (mean(all_ms) * 100.0).round() / 100.0,
        "stddevMs": (stddev(all_ms) * 100.0).round() / 100.0,
        "p50Ms": (percentile(all_ms, 50.0) * 100.0).round() / 100.0,
        "p95Ms": (percentile(all_ms, 95.0) * 100.0).round() / 100.0,
        "p99Ms": (percentile(all_ms, 99.0) * 100.0).round() / 100.0,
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

fn push_run_stats(
    result: &Value,
    all_ms: &mut Vec<f64>,
    run_totals: &mut Vec<f64>,
    failed_runs: &mut usize,
    runs: &mut Vec<Value>,
) {
    let summary = summarize_run_value(result);
    let failed = summary.get("failed").and_then(|v| v.as_u64()).unwrap_or(0);
    let http_errors = summary
        .get("httpErrors")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    if failed > 0 || http_errors > 0 {
        *failed_runs += 1;
    }
    let steps = result
        .get("steps")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let step_ms: Vec<f64> = steps.iter().filter_map(step_elapsed_ms).collect();
    all_ms.extend(step_ms.iter().copied());
    if !step_ms.is_empty() {
        run_totals.push(step_ms.iter().sum());
    }
    runs.push(summary);
}

/// Aggregate already-collected collection-run payloads into a bench report.
pub fn aggregate_bench_runs(run_results: &[Value]) -> Result<Value, String> {
    if run_results.is_empty() {
        return Err("repeats must be >= 1".into());
    }
    let mut runs = Vec::new();
    let mut all_ms = Vec::new();
    let mut run_totals = Vec::new();
    let mut failed_runs = 0usize;
    for result in run_results {
        push_run_stats(result, &mut all_ms, &mut run_totals, &mut failed_runs, &mut runs);
    }
    let repeats = run_results.len();
    let success_rate =
        ((repeats - failed_runs) as f64 / repeats as f64 * 10000.0).round() / 10000.0;
    Ok(json!({
        "repeats": repeats,
        "failedRuns": failed_runs,
        "successRate": success_rate,
        "ok": failed_runs == 0,
        "timing": timing_block(&all_ms),
        "runTotals": timing_block(&run_totals),
        "runs": runs,
    }))
}

/// Run `run_once` `repeats` times and aggregate timing / failure stats.
pub fn run_bench<F>(mut run_once: F, repeats: usize) -> Result<Value, String>
where
    F: FnMut() -> Result<Value, String>,
{
    if repeats < 1 {
        return Err("repeats must be >= 1".into());
    }
    let mut collected = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        collected.push(run_once()?);
    }
    aggregate_bench_runs(&collected)
}

/// Same as [`run_bench`] but invokes `on_repeat(index, total, summary)` after each run.
pub fn run_bench_with_progress<F, P>(
    mut run_once: F,
    repeats: usize,
    mut on_repeat: P,
) -> Result<Value, String>
where
    F: FnMut() -> Result<Value, String>,
    P: FnMut(usize, usize, &Value),
{
    if repeats < 1 {
        return Err("repeats must be >= 1".into());
    }
    let mut collected = Vec::with_capacity(repeats);
    for index in 0..repeats {
        let result = run_once()?;
        let summary = summarize_run_value(&result);
        on_repeat(index + 1, repeats, &summary);
        collected.push(result);
    }
    aggregate_bench_runs(&collected)
}

pub fn compare_bench(
    current: &Value,
    baseline: &Value,
    p95_budget: Option<f64>,
    mean_budget: Option<f64>,
    factor: f64,
    max_failed_runs: Option<usize>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let current_timing = current.get("timing").cloned().unwrap_or(Value::Object(Map::new()));
    let baseline_timing = baseline.get("timing").cloned().unwrap_or(Value::Object(Map::new()));
    let current_p95 = current_timing
        .get("p95Ms")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let baseline_p95 = baseline_timing
        .get("p95Ms")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let current_mean = current_timing
        .get("meanMs")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let baseline_mean = baseline_timing
        .get("meanMs")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let limit = p95_budget.or_else(|| {
        if baseline_p95 > 0.0 {
            Some(baseline_p95 * factor)
        } else {
            None
        }
    });
    if let Some(limit) = limit {
        if current_p95 > limit {
            errors.push(format!(
                "p95 {current_p95}ms exceeds budget {:.2}ms",
                (limit * 100.0).round() / 100.0
            ));
        }
    }

    let mean_limit = mean_budget.or_else(|| {
        if baseline_mean > 0.0 {
            Some(baseline_mean * factor)
        } else {
            None
        }
    });
    if let Some(limit) = mean_limit {
        if current_mean > limit {
            errors.push(format!(
                "mean {current_mean}ms exceeds budget {:.2}ms",
                (limit * 100.0).round() / 100.0
            ));
        }
    }

    let failed = current
        .get("failedRuns")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    if let Some(max) = max_failed_runs {
        if failed > max {
            errors.push(format!(
                "{failed} bench runs had failing tests or HTTP errors"
            ));
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_repeats() {
        let report = run_bench(
            || {
                Ok(json!({
                    "collectionName": "demo",
                    "passed": 1,
                    "failed": 0,
                    "steps": [{
                        "saved": {"name": "A"},
                        "response": {"elapsedMs": 10},
                        "testResults": {"failed": 0}
                    }]
                }))
            },
            3,
        )
        .unwrap();
        assert_eq!(report["repeats"], 3);
        assert_eq!(report["failedRuns"], 0);
    }

    #[test]
    fn aggregate_bench_runs_reports_percentiles() {
        let runs = vec![
            json!({
                "passed": 1, "failed": 0,
                "steps": [{ "response": { "elapsedMs": 10 }, "testResults": { "failed": 0 } }]
            }),
            json!({
                "passed": 1, "failed": 0,
                "steps": [{ "response": { "elapsedMs": 20 }, "testResults": { "failed": 0 } }]
            }),
            json!({
                "passed": 0, "failed": 1,
                "steps": [{ "response": { "elapsedMs": 30 }, "testResults": { "failed": 1 } }]
            }),
        ];
        let report = aggregate_bench_runs(&runs).unwrap();
        assert_eq!(report["repeats"], 3);
        assert_eq!(report["failedRuns"], 1);
        assert!(report["timing"]["p50Ms"].as_f64().unwrap() > 0.0);
        assert!(report["timing"]["p95Ms"].as_f64().unwrap() >= report["timing"]["p50Ms"].as_f64().unwrap());
    }
}
