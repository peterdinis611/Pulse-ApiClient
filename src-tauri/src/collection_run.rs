use pulse_core::{
    aggregate_bench_runs, run_collection_with_progress, CollectionRunInput, CollectionRunResult,
    CollectionRunStep, HttpRequestPayload,
};
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::http;
use crate::state::HttpState;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CollectionRunProgress {
    index: u32,
    total: u32,
    name: String,
    status: Option<u16>,
    elapsed_ms: Option<u64>,
    error: Option<String>,
    passed: Option<u32>,
    failed: Option<u32>,
}

pub async fn run_native_collection(
    app: &AppHandle,
    state: &HttpState,
    input: CollectionRunInput,
) -> CollectionRunResult {
    let state_send = state.clone();
    let state_batch = state.clone();
    let app_progress = app.clone();

    run_collection_with_progress(
        input,
        move |payload: HttpRequestPayload| {
            let state = state_send.clone();
            async move { http::execute_request(&state, payload).await }
        },
        Some(move |payloads: Vec<HttpRequestPayload>| {
            let state = state_batch.clone();
            async move {
                let tasks = payloads.into_iter().map(|payload| {
                    let state = state.clone();
                    async move {
                        match http::execute_request(&state, payload).await {
                            Ok(response) => (Some(response), None),
                            Err(error) => (None, Some(error)),
                        }
                    }
                });
                futures_util::future::join_all(tasks).await
            }
        }),
        move |step, index, total| {
            emit_step(&app_progress, step, index, total);
        },
    )
    .await
}

fn emit_step(app: &AppHandle, step: &CollectionRunStep, index: u32, total: u32) {
    let _ = app.emit(
        "collection-run-progress",
        CollectionRunProgress {
            index,
            total,
            name: step.saved.name.clone(),
            status: step.response.as_ref().map(|response| response.status),
            elapsed_ms: step.response.as_ref().map(|response| response.elapsed_ms),
            error: step.error.clone(),
            passed: step.test_results.as_ref().map(|tests| tests.passed),
            failed: step.test_results.as_ref().map(|tests| tests.failed),
        },
    );
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct BenchRunProgress {
    index: u32,
    total: u32,
    collection_name: String,
    passed: u32,
    failed: u32,
    http_errors: u32,
}

/// Repeat a collection run and return the pulse-core bench report (p50/p95/…).
pub async fn run_native_bench(
    app: &AppHandle,
    state: &HttpState,
    input: CollectionRunInput,
    repeats: u32,
) -> Result<Value, String> {
    let repeats = repeats.max(1).min(50) as usize;
    let collection_name = input.collection_name.clone();
    let mut collected = Vec::with_capacity(repeats);
    for index in 0..repeats {
        let result = run_native_collection(app, state, input.clone()).await;
        let value = serde_json::to_value(&result).map_err(|e| e.to_string())?;
        let summary = pulse_core::summarize_run_value(&value);
        let _ = app.emit(
            "bench-run-progress",
            BenchRunProgress {
                index: (index + 1) as u32,
                total: repeats as u32,
                collection_name: collection_name.clone(),
                passed: summary
                    .get("passed")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
                failed: summary
                    .get("failed")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
                http_errors: summary
                    .get("httpErrors")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
            },
        );
        collected.push(value);
    }
    aggregate_bench_runs(&collected)
}
