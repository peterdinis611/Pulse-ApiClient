use std::collections::HashMap;
use std::future::Future;

use serde::{Deserialize, Serialize};

use crate::inherit::{apply_request_inheritance, collect_folder_variables};
use crate::prepare::{interpolate_request, to_http_payload};
use crate::test_runner::{run_http_tests, run_pre_request_script_with_env, TestRunResult};
use crate::types::{
    CollectionDto, EnvVariable, EnvironmentDto, HttpRequestPayload, HttpResponsePayload, SavedRequestDto,
};
use crate::vars::{apply_mutations, merge_variable_layers};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRunInput {
    pub collection_id: String,
    pub collection_name: String,
    pub requests: Vec<SavedRequestDto>,
    pub environment: Option<EnvironmentDto>,
    #[serde(default)]
    pub globals: Vec<EnvVariable>,
    pub collection: Option<CollectionDto>,
    #[serde(default)]
    pub data_rows: Vec<HashMap<String, String>>,
    pub data_file_name: Option<String>,
    pub folder_path: Option<String>,
    /// Batch path only: max in-flight requests per batch chunk. `None` / `0` = one batch for all requests.
    #[serde(default)]
    pub concurrency: Option<u32>,
    /// Sequential path only: extra attempts after a send `Err` (default 0).
    #[serde(default)]
    pub max_retries: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRunStep {
    pub saved: SavedRequestDto,
    pub response: Option<HttpResponsePayload>,
    pub error: Option<String>,
    pub test_results: Option<TestRunResult>,
    pub iteration: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRunResult {
    pub collection_id: String,
    pub collection_name: String,
    pub passed: u32,
    pub failed: u32,
    pub total_tests: u32,
    pub steps: Vec<CollectionRunStep>,
    pub folder_path: Option<String>,
    pub data_file_name: Option<String>,
    pub iterations: u32,
}

fn env_json(variables: &[EnvVariable]) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for item in variables {
        if item.enabled && !item.key.trim().is_empty() {
            map.insert(item.key.trim().to_string(), serde_json::Value::String(item.value.clone()));
        }
    }
    serde_json::Value::Object(map)
}

fn with_data_row(base: &[EnvVariable], row: Option<&HashMap<String, String>>) -> Vec<EnvVariable> {
    let mut vars = base.to_vec();
    if let Some(row) = row {
        apply_mutations(
            &mut vars,
            &row.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>(),
        );
    }
    vars
}

fn needs_sequential(input: &CollectionRunInput) -> bool {
    !input.data_rows.is_empty()
        || input.requests.iter().any(|item| !item.request.pre_request_script.trim().is_empty())
        || input
            .collection
            .as_ref()
            .map(|col| {
                col.pre_request_script.as_deref().unwrap_or("").trim().is_empty() == false
                    || col
                        .folder_configs
                        .iter()
                        .any(|folder| folder.pre_request_script.as_deref().unwrap_or("").trim().is_empty() == false)
            })
            .unwrap_or(false)
}

fn merged_vars(input: &CollectionRunInput, folder: Option<&str>, environment: &[EnvVariable]) -> Vec<EnvVariable> {
    merge_variable_layers(&[
        input.globals.clone(),
        input.collection.as_ref().map(|col| col.variables.clone()).unwrap_or_default(),
        collect_folder_variables(input.collection.as_ref(), folder),
        environment.to_vec(),
    ])
}

fn evaluate_step(saved: SavedRequestDto, response: Option<HttpResponsePayload>, error: Option<String>) -> CollectionRunStep {
    if let Some(message) = error {
        return CollectionRunStep {
            test_results: Some(crate::test_runner::single_failure(&saved.name, &message)),
            saved,
            response,
            error: Some(message),
            iteration: None,
        };
    }
    let Some(response) = response else {
        return CollectionRunStep {
            saved,
            response: None,
            error: None,
            test_results: None,
            iteration: None,
        };
    };
    let tests = saved.request.tests.trim();
    if tests.is_empty() {
        return CollectionRunStep {
            saved,
            response: Some(response),
            error: None,
            test_results: None,
            iteration: None,
        };
    }
    let test_results = run_http_tests(tests, &response);
    CollectionRunStep {
        saved,
        response: Some(response),
        error: None,
        test_results: Some(test_results),
        iteration: None,
    }
}

fn tally(result: &mut CollectionRunResult, step: &CollectionRunStep) {
    if let Some(tests) = &step.test_results {
        result.passed += tests.passed;
        result.failed += tests.failed;
        result.total_tests += tests.total;
    }
}

/// Send once, then retry up to `max_retries` more times while the send returns `Err`.
async fn send_with_retry<S, F>(
    send: &mut S,
    payload: &HttpRequestPayload,
    max_retries: u32,
) -> Result<HttpResponsePayload, String>
where
    S: FnMut(HttpRequestPayload) -> F,
    F: Future<Output = Result<HttpResponsePayload, String>>,
{
    let mut attempt = 0u32;
    loop {
        match send(payload.clone()).await {
            Ok(response) => return Ok(response),
            Err(error) => {
                if attempt >= max_retries {
                    return Err(error);
                }
                attempt += 1;
            }
        }
    }
}

pub async fn run_collection<S, F, B, BF>(
    input: CollectionRunInput,
    send: S,
    send_batch: Option<B>,
) -> CollectionRunResult
where
    S: FnMut(HttpRequestPayload) -> F,
    F: Future<Output = Result<HttpResponsePayload, String>>,
    B: FnMut(Vec<HttpRequestPayload>) -> BF,
    BF: Future<Output = Vec<(Option<HttpResponsePayload>, Option<String>)>>,
{
    run_collection_with_progress(input, send, send_batch, |_, _, _| {}).await
}

pub async fn run_collection_with_progress<S, F, B, BF, P>(
    input: CollectionRunInput,
    mut send: S,
    mut send_batch: Option<B>,
    mut on_step: P,
) -> CollectionRunResult
where
    S: FnMut(HttpRequestPayload) -> F,
    F: Future<Output = Result<HttpResponsePayload, String>>,
    B: FnMut(Vec<HttpRequestPayload>) -> BF,
    BF: Future<Output = Vec<(Option<HttpResponsePayload>, Option<String>)>>,
    P: FnMut(&CollectionRunStep, u32, u32),
{
    let rows: Vec<Option<HashMap<String, String>>> = if input.data_rows.is_empty() {
        vec![None]
    } else {
        input.data_rows.iter().cloned().map(Some).collect()
    };
    let mut result = CollectionRunResult {
        collection_id: input.collection_id.clone(),
        collection_name: input.collection_name.clone(),
        passed: 0,
        failed: 0,
        total_tests: 0,
        steps: Vec::new(),
        folder_path: input.folder_path.clone(),
        data_file_name: input.data_file_name.clone(),
        iterations: rows.len() as u32,
    };

    pulse_log::info!(
        "pulse.run",
        "collection started";
        "collection" => &result.collection_name,
        "requests" => input.requests.len(),
        "iterations" => result.iterations,
    );

    if !needs_sequential(&input) && input.requests.len() > 1 {
        if let Some(batch) = send_batch.as_mut() {
            let env = input.environment.as_ref().map(|item| item.variables.clone()).unwrap_or_default();
            let payloads: Vec<HttpRequestPayload> = input
                .requests
                .iter()
                .map(|saved| {
                    let inherited = apply_request_inheritance(
                        saved.request.clone(),
                        input.collection.as_ref(),
                        saved.folder.as_deref(),
                    );
                    let vars = merged_vars(&input, saved.folder.as_deref(), &env);
                    let prepared = interpolate_request(inherited, &vars);
                    to_http_payload(&prepared, Some(saved.id.clone()))
                })
                .collect();
            let chunk_size = match input.concurrency {
                Some(n) if n > 0 => n as usize,
                _ => payloads.len().max(1),
            };
            let mut batch_results: Vec<(Option<HttpResponsePayload>, Option<String>)> =
                Vec::with_capacity(payloads.len());
            let mut pending = payloads;
            while !pending.is_empty() {
                let rest = if pending.len() > chunk_size {
                    pending.split_off(chunk_size)
                } else {
                    Vec::new()
                };
                batch_results.extend(batch(pending).await);
                pending = rest;
            }
            let total = input.requests.len() as u32;
            for (index, saved) in input.requests.into_iter().enumerate() {
                let (response, error) = batch_results.get(index).cloned().unwrap_or((None, Some("missing batch result".into())));
                let step = evaluate_step(saved, response, error);
                tally(&mut result, &step);
                on_step(&step, (index as u32) + 1, total);
                result.steps.push(step);
            }
            pulse_log::info!(
                "pulse.run",
                "collection finished";
                "collection" => &result.collection_name,
                "passed" => result.passed,
                "failed" => result.failed,
                "steps" => result.steps.len(),
                "mode" => "batch",
            );
            return result;
        }
    }

    let total = (rows.len() * input.requests.len()) as u32;
    let max_retries = input.max_retries.unwrap_or(0);
    let mut n = 0u32;
    let mut active_env: Vec<EnvVariable>;
    for (iteration, row) in rows.iter().enumerate() {
        active_env = with_data_row(
            input.environment.as_ref().map(|item| item.variables.as_slice()).unwrap_or(&[]),
            row.as_ref(),
        );
        for saved in &input.requests {
            let inherited = apply_request_inheritance(
                saved.request.clone(),
                input.collection.as_ref(),
                saved.folder.as_deref(),
            );
            let vars = merged_vars(&input, saved.folder.as_deref(), &active_env);
            let script = inherited.pre_request_script.trim().to_string();
            if !script.is_empty() {
                let pre = run_pre_request_script_with_env(&script, &env_json(&vars));
                apply_mutations(
                    &mut active_env,
                    &pre.mutations.iter().map(|item| (item.key.clone(), item.value.clone())).collect::<Vec<_>>(),
                );
            }
            let vars = merged_vars(&input, saved.folder.as_deref(), &active_env);
            let prepared = interpolate_request(inherited, &vars);
            let payload = to_http_payload(&prepared, Some(format!("{}-{}", saved.id, iteration)));
            let outcome = send_with_retry(&mut send, &payload, max_retries).await;
            let mut step = match outcome {
                Ok(response) => evaluate_step(saved.clone(), Some(response), None),
                Err(error) => evaluate_step(saved.clone(), None, Some(error)),
            };
            if rows.len() > 1 {
                step.iteration = Some((iteration + 1) as u32);
            }
            n += 1;
            tally(&mut result, &step);
            on_step(&step, n, total);
            result.steps.push(step);
        }
    }
    pulse_log::info!(
        "pulse.run",
        "collection finished";
        "collection" => &result.collection_name,
        "passed" => result.passed,
        "failed" => result.failed,
        "steps" => result.steps.len(),
    );
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Ready;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex, Once};

    static SILENCE_LOGS: Once = Once::new();

    fn silence_logs() {
        SILENCE_LOGS.call_once(|| pulse_log::init(None));
    }

    type NoBatch = fn(Vec<HttpRequestPayload>) -> Ready<Vec<(Option<HttpResponsePayload>, Option<String>)>>;

    fn ok_response() -> HttpResponsePayload {
        HttpResponsePayload {
            status: 200,
            status_text: "OK".into(),
            headers: Vec::new(),
            body: "{}".into(),
            body_encoding: "utf8".into(),
            elapsed_ms: 1,
            dns_ms: None,
            tls_ms: None,
            ttfb_ms: None,
            download_ms: None,
            total_ms: None,
            size_bytes: 2,
            content_type: None,
            from_cache: false,
            cache_age_ms: None,
            request_id: None,
        }
    }

    fn input(request_count: usize, extra: serde_json::Value) -> CollectionRunInput {
        let requests: Vec<serde_json::Value> = (0..request_count)
            .map(|i| {
                serde_json::json!({
                    "id": format!("r{i}"),
                    "name": format!("req {i}"),
                    "collectionId": "c1",
                    "request": { "url": "https://example.test/", "method": "GET" }
                })
            })
            .collect();
        let mut value = serde_json::json!({
            "collectionId": "c1",
            "collectionName": "Col",
            "requests": requests,
        });
        value
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(value).unwrap()
    }

    #[tokio::test]
    async fn sequential_retries_failed_send_until_success() {
        silence_logs();
        let attempts = Arc::new(AtomicU32::new(0));
        let counter = attempts.clone();
        let result = run_collection(
            input(1, serde_json::json!({ "maxRetries": 2 })),
            move |_payload| {
                let n = counter.fetch_add(1, Ordering::SeqCst);
                async move {
                    if n < 2 {
                        Err("boom".to_string())
                    } else {
                        Ok(ok_response())
                    }
                }
            },
            None::<NoBatch>,
        )
        .await;
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
        assert_eq!(result.steps.len(), 1);
        assert!(result.steps[0].error.is_none());
        assert!(result.steps[0].response.is_some());
    }

    #[tokio::test]
    async fn sequential_does_not_retry_by_default() {
        let attempts = Arc::new(AtomicU32::new(0));
        let counter = attempts.clone();
        let result = run_collection(
            input(1, serde_json::json!({})),
            move |_payload| {
                counter.fetch_add(1, Ordering::SeqCst);
                async { Err::<HttpResponsePayload, _>("boom".to_string()) }
            },
            None::<NoBatch>,
        )
        .await;
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert_eq!(result.steps[0].error.as_deref(), Some("boom"));
    }

    #[tokio::test]
    async fn sequential_gives_up_after_max_retries() {
        let attempts = Arc::new(AtomicU32::new(0));
        let counter = attempts.clone();
        let result = run_collection(
            input(1, serde_json::json!({ "maxRetries": 1 })),
            move |_payload| {
                counter.fetch_add(1, Ordering::SeqCst);
                async { Err::<HttpResponsePayload, _>("boom".to_string()) }
            },
            None::<NoBatch>,
        )
        .await;
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(result.steps[0].error.as_deref(), Some("boom"));
    }

    #[tokio::test]
    async fn batch_path_chunks_by_concurrency() {
        let sizes = Arc::new(Mutex::new(Vec::<usize>::new()));
        let recorded = sizes.clone();
        let result = run_collection(
            input(5, serde_json::json!({ "concurrency": 2 })),
            |_payload| async { Ok(ok_response()) },
            Some(move |payloads: Vec<HttpRequestPayload>| {
                recorded.lock().unwrap().push(payloads.len());
                async move { payloads.iter().map(|_| (Some(ok_response()), None)).collect() }
            }),
        )
        .await;
        assert_eq!(*sizes.lock().unwrap(), vec![2, 2, 1]);
        assert_eq!(result.steps.len(), 5);
        assert!(result.steps.iter().all(|step| step.response.is_some()));
    }

    #[tokio::test]
    async fn batch_path_single_chunk_when_unbounded() {
        let sizes = Arc::new(Mutex::new(Vec::<usize>::new()));
        let recorded = sizes.clone();
        let result = run_collection(
            input(3, serde_json::json!({})),
            |_payload| async { Ok(ok_response()) },
            Some(move |payloads: Vec<HttpRequestPayload>| {
                recorded.lock().unwrap().push(payloads.len());
                async move { payloads.iter().map(|_| (Some(ok_response()), None)).collect() }
            }),
        )
        .await;
        assert_eq!(*sizes.lock().unwrap(), vec![3]);
        assert_eq!(result.steps.len(), 3);
    }
}
