//! Python-MCP parity tools + thin core adapters (bench/HAR/collections/junit/last_run/…).
use crate::last_run::{load_last_run, save_last_run};
use crate::notify::{emit_progress, ProgressToken};
use crate::out_io::{read_json_file, resolve_path, write_out_json, write_out_text};
use crate::state::MOCK_STATE;
use crate::util::{
    arg_str, collection_run_from_workspace, confirmed, json_text, text, workspace_root,
};
use pulse_core::compare_bench;
use pulse_core::export_collection;
use pulse_core::filter_sse_events;
use pulse_core::describe_grpc_target;
use pulse_core::har_to_pulse;
use pulse_core::{format_history_analytics_markdown, summarize_history};
use pulse_core::import_collection;
use pulse_core::is_mutating_method;
use pulse_core::openapi_convert;
use pulse_core::openapi_export_spec;
use pulse_core::parse_sse_text;
use pulse_core::pretty_any_sorted;
use pulse_core::pulse_to_har;
use pulse_core::route_agent_input;
use pulse_core::routes_from_saved_requests;
use pulse_core::run_collection_with_progress;
use pulse_core::simple_http::send_once;
use pulse_core::start_mock_server_on;
use pulse_core::summarize_run_value;
use pulse_core::to_junit;
use pulse_core::types::HttpRequestPayload;
use pulse_core::validate_json_schema;
use pulse_core::workspace_fs::{load_workspace, save_request};
use pulse_core::MockRoute;
use serde_json::{json, Value};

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

fn percentile(values: &[f64], pct: f64) -> f64 {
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

fn timing_block(values: &[f64]) -> Value {
    let min = if values.is_empty() {
        0.0
    } else {
        values.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    json!({
        "count": values.len(),
        "minMs": min,
        "maxMs": values.iter().cloned().fold(0.0_f64, f64::max),
        "meanMs": (mean(values) * 100.0).round() / 100.0,
        "stddevMs": (stddev(values) * 100.0).round() / 100.0,
        "p50Ms": (percentile(values, 50.0) * 100.0).round() / 100.0,
        "p95Ms": (percentile(values, 95.0) * 100.0).round() / 100.0,
        "p99Ms": (percentile(values, 99.0) * 100.0).round() / 100.0
    })
}

pub(crate) async fn dispatch_parity(
    name: &str,
    arguments: &Value,
    progress: &ProgressToken,
) -> Option<Value> {
    Some(match name {
        "pulse_bench" => tool_bench(arguments, progress).await,
        "pulse_har" => tool_har(arguments),
        "pulse_import_collection" => tool_import_collection(arguments),
        "pulse_export_collection" => tool_export_collection(arguments),
        "pulse_write_collection" => tool_write_collection(arguments),
        "pulse_openapi" => tool_openapi(arguments),
        "pulse_export_openapi" => tool_export_openapi(arguments),
        "pulse_workspace_import_openapi" => tool_workspace_import_openapi(arguments),
        "pulse_junit" => tool_junit(arguments),
        "pulse_history_analytics" => tool_history_analytics(arguments),
        "pulse_grpc" => tool_grpc(arguments),
        "pulse_last_run" => tool_last_run(arguments),
        "pulse_validate_run" => tool_validate_run(arguments),
        "pulse_filter_sse" => tool_filter_sse(arguments),
        "pulse_route_agent" => tool_route_agent(arguments),
        "pulse_pretty_sorted" => tool_pretty_sorted(arguments),
        "pulse_logs" => tool_logs(arguments),
        _ => return None,
    })
}

pub(crate) async fn run_collection_once(
    arguments: &Value,
    progress: &ProgressToken,
) -> Result<Value, String> {
    let input = collection_run_from_workspace(arguments)?;
    let mutating = input
        .requests
        .iter()
        .any(|item| is_mutating_method(&item.request.method));
    if mutating && !confirmed(arguments) {
        return Err("Collection includes mutating methods — pass confirm=true to run.".into());
    }
    let result = run_collection_with_progress(
        input,
        |payload| async move { send_once(payload).await },
        Some(|payloads: Vec<HttpRequestPayload>| async move {
            let mut results = Vec::with_capacity(payloads.len());
            for payload in payloads {
                results.push(match send_once(payload).await {
                    Ok(response) => (Some(response), None),
                    Err(error) => (None, Some(error)),
                });
            }
            results
        }),
        |step, index, total| {
            let name = step.saved.name.clone();
            let status = if step.error.is_some()
                || step
                    .test_results
                    .as_ref()
                    .map(|t| t.failed > 0)
                    .unwrap_or(false)
            {
                "fail"
            } else {
                "ok"
            };
            let ms = step.response.as_ref().map(|r| r.elapsed_ms).unwrap_or(0);
            emit_progress(
                progress,
                index as u64,
                Some(total as u64),
                &format!("{name} [{status}] {ms}ms"),
            );
        },
    )
    .await;
    let value = serde_json::to_value(result).unwrap_or(Value::Null);
    save_last_run(&value);
    Ok(value)
}

async fn tool_bench(arguments: &Value, progress: &ProgressToken) -> Value {
    let repeats = arguments
        .get("repeats")
        .and_then(|v| v.as_u64())
        .unwrap_or(5) as usize;
    let factor = arguments
        .get("factor")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.2);
    let p95_budget = arguments
        .get("p95Budget")
        .or_else(|| arguments.get("budgetP95"))
        .and_then(|v| v.as_f64());
    let baseline = match arguments.get("baseline") {
        Some(Value::Object(_)) => arguments.get("baseline").cloned().unwrap(),
        Some(Value::String(path)) => match resolve_path(path).and_then(|p| read_json_file(&p).ok()) {
            Some(value) => value,
            None => return text(format!("No such baseline file: {path}"), true),
        },
        _ => json!({}),
    };
    let mut collected = Vec::new();
    let mut all_step_ms = Vec::new();
    let mut run_totals = Vec::new();
    let mut failed_runs = 0usize;
    for index in 0..repeats {
        match run_collection_once(arguments, progress).await {
            Ok(result) => {
                let summary = summarize_run_value(&result);
                emit_progress(
                    progress,
                    (index + 1) as u64,
                    Some(repeats as u64),
                    &format!("bench {}/{}", index + 1, repeats),
                );
                let failed = summary.get("failed").and_then(|v| v.as_u64()).unwrap_or(0);
                let http_errors = summary
                    .get("httpErrors")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                if failed > 0 || http_errors > 0 {
                    failed_runs += 1;
                }
                let steps = result
                    .get("steps")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                let step_ms: Vec<f64> = steps
                    .iter()
                    .filter_map(|step| {
                        step.pointer("/response/totalMs")
                            .or_else(|| step.pointer("/response/elapsedMs"))
                            .and_then(|v| v.as_f64().or_else(|| v.as_u64().map(|n| n as f64)))
                    })
                    .collect();
                all_step_ms.extend(step_ms.iter().copied());
                if !step_ms.is_empty() {
                    run_totals.push(step_ms.iter().sum());
                }
                collected.push(summary);
            }
            Err(error) => return text(error, true),
        }
    }
    let report = json!({
        "repeats": repeats,
        "failedRuns": failed_runs,
        "successRate": if repeats == 0 { 0.0 } else { ((repeats - failed_runs) as f64 / repeats as f64 * 10000.0).round() / 10000.0 },
        "ok": failed_runs == 0,
        "timing": timing_block(&all_step_ms),
        "runTotals": timing_block(&run_totals),
        "runs": collected
    });
    let errors = compare_bench(&report, &baseline, p95_budget, None, factor, Some(0));
    let mut body = report.as_object().cloned().unwrap_or_default();
    body.insert("ok".into(), json!(errors.is_empty()));
    body.insert("errors".into(), json!(errors));
    json_text(&Value::Object(body), !errors.is_empty())
}

fn tool_har(arguments: &Value) -> Value {
    let path = arg_str(arguments, "path");
    let Some(file) = resolve_path(&path) else {
        return text(format!("No such HAR file: {path}"), true);
    };
    let har = match read_json_file(&file) {
        Ok(value) => value,
        Err(error) => return text(error, true),
    };
    let payload = if arguments.get("export") == Some(&Value::Bool(true)) {
        pulse_to_har(&har)
    } else {
        har_to_pulse(&har)
    };
    if arguments.get("inline") == Some(&Value::Bool(true)) {
        return json_text(&payload, false);
    }
    let name = arg_str(arguments, "name");
    let name = if name.is_empty() {
        file.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("har")
            .to_string()
    } else {
        name
    };
    match write_out_json(&payload, &name) {
        Ok(path) => json_text(
            &json!({
                "path": path.display().to_string(),
                "requests": payload.get("collections").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0)
            }),
            false,
        ),
        Err(error) => text(error, true),
    }
}

fn tool_import_collection(arguments: &Value) -> Value {
    let path = arg_str(arguments, "path");
    let Some(file) = resolve_path(&path) else {
        return text(format!("No such collection file: {path}"), true);
    };
    let raw = match std::fs::read_to_string(&file) {
        Ok(raw) => raw,
        Err(error) => return text(error.to_string(), true),
    };
    let mut fmt = arg_str(arguments, "format");
    if fmt.is_empty() {
        fmt = "auto".into();
    }
    let payload = match import_collection(&raw, &fmt) {
        Ok(payload) => payload,
        Err(error) => return text(error, true),
    };
    if arguments.get("inline") == Some(&Value::Bool(true)) {
        return json_text(&payload, false);
    }
    let name = arg_str(arguments, "name");
    let name = if name.is_empty() {
        format!(
            "{}-{}",
            file.file_stem().and_then(|s| s.to_str()).unwrap_or("collection"),
            fmt
        )
    } else {
        name
    };
    match write_out_json(&payload, &name) {
        Ok(path) => json_text(
            &json!({
                "path": path.display().to_string(),
                "requests": payload.get("collections").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0)
            }),
            false,
        ),
        Err(error) => text(error, true),
    }
}

fn tool_export_collection(arguments: &Value) -> Value {
    let fmt = arg_str(arguments, "format");
    if !matches!(fmt.as_str(), "postman" | "bruno" | "insomnia") {
        return text("format must be postman|bruno|insomnia", true);
    }
    let payload = if let Some(raw) = arguments.get("collection") {
        match raw {
            Value::String(raw) => match serde_json::from_str(raw) {
                Ok(value) => value,
                Err(error) => return text(error.to_string(), true),
            },
            other => other.clone(),
        }
    } else {
        let path = arg_str(arguments, "path");
        let Some(file) = resolve_path(&path) else {
            return text(format!("No such collection file: {path}"), true);
        };
        match read_json_file(&file) {
            Ok(value) => value,
            Err(error) => return text(error, true),
        }
    };
    let exported = match export_collection(&payload, &fmt) {
        Ok(body) => body,
        Err(error) => return text(error, true),
    };
    if arguments.get("inline") == Some(&Value::Bool(true)) {
        return text(exported, false);
    }
    let name = arg_str(arguments, "name");
    let name = if name.is_empty() {
        format!("collection-{fmt}")
    } else {
        name
    };
    match write_out_text(&exported, &name, ".json") {
        Ok(path) => json_text(&json!({ "path": path.display().to_string(), "format": fmt }), false),
        Err(error) => text(error, true),
    }
}

fn tool_write_collection(arguments: &Value) -> Value {
    let Some(raw) = arguments.get("collection") else {
        return text("collection must be a Pulse export JSON object", true);
    };
    let payload = match raw {
        Value::String(raw) => match serde_json::from_str(raw) {
            Ok(value) => value,
            Err(error) => return text(error.to_string(), true),
        },
        other => other.clone(),
    };
    let name = arg_str(arguments, "name");
    let name = if name.is_empty() {
        "collection".into()
    } else {
        name
    };
    match write_out_json(&payload, &name) {
        Ok(path) => json_text(
            &json!({
                "path": path.display().to_string(),
                "requests": payload.get("collections").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0)
            }),
            false,
        ),
        Err(error) => text(error, true),
    }
}

fn tool_openapi(arguments: &Value) -> Value {
    let path = arg_str(arguments, "path");
    let Some(file) = resolve_path(&path) else {
        return text(format!("No such OpenAPI file: {path}"), true);
    };
    let spec = match read_json_file(&file) {
        Ok(value) => value,
        Err(error) => return text(error, true),
    };
    let payload = openapi_convert(&spec);
    if arguments.get("inline") == Some(&Value::Bool(true)) {
        return json_text(&payload, false);
    }
    let name = arg_str(arguments, "name");
    let name = if name.is_empty() {
        file.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("openapi")
            .to_string()
    } else {
        name
    };
    match write_out_json(&payload, &name) {
        Ok(path) => json_text(
            &json!({
                "path": path.display().to_string(),
                "requests": payload.get("collections").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0)
            }),
            false,
        ),
        Err(error) => text(error, true),
    }
}

fn tool_export_openapi(arguments: &Value) -> Value {
    let payload =
        if let Some(raw) = arguments.get("collection").or_else(|| arguments.get("payload")) {
            match raw {
                Value::String(raw) => match serde_json::from_str(raw) {
                    Ok(value) => value,
                    Err(error) => return text(error.to_string(), true),
                },
                other => other.clone(),
            }
        } else {
            let path = arg_str(arguments, "path");
            let Some(file) = resolve_path(&path) else {
                return text(format!("No such collection file: {path}"), true);
            };
            match read_json_file(&file) {
                Ok(value) => value,
                Err(error) => return text(error, true),
            }
        };
    let exported = openapi_export_spec(&payload);
    if arguments.get("inline") == Some(&Value::Bool(true)) {
        return json_text(&exported, false);
    }
    let name = arg_str(arguments, "name");
    let name = if name.is_empty() {
        "openapi-export".into()
    } else {
        name
    };
    match write_out_json(&exported, &name) {
        Ok(path) => json_text(
            &json!({
                "path": path.display().to_string(),
                "paths": exported.get("paths").and_then(|v| v.as_object()).map(|m| m.len()).unwrap_or(0)
            }),
            false,
        ),
        Err(error) => text(error, true),
    }
}

fn tool_workspace_import_openapi(arguments: &Value) -> Value {
    let root = match workspace_root() {
        Ok(root) => root,
        Err(error) => return text(error, true),
    };
    let path = arg_str(arguments, "path");
    let Some(file) = resolve_path(&path) else {
        return text(format!("No such OpenAPI file: {path}"), true);
    };
    let spec = match read_json_file(&file) {
        Ok(value) => value,
        Err(error) => return text(error, true),
    };
    let payload = openapi_convert(&spec);
    let group_name = {
        let value = arg_str(arguments, "collection");
        if value.is_empty() {
            payload
                .get("collectionGroups")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|g| g.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("imported")
                .to_string()
        } else {
            value
        }
    };
    let mut written = Vec::new();
    for saved in payload
        .get("collections")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        match serde_json::from_value(saved.clone()) {
            Ok(saved) => match save_request(&root, &saved, &group_name) {
                Ok(path) => written.push(path),
                Err(error) => return text(error, true),
            },
            Err(error) => return text(error.to_string(), true),
        }
    }
    json_text(
        &json!({
            "collection": group_name,
            "written": written,
            "count": written.len()
        }),
        false,
    )
}

fn tool_junit(arguments: &Value) -> Value {
    let result = if let Some(raw) = arguments.get("result") {
        match raw {
            Value::String(raw) => match serde_json::from_str(raw) {
                Ok(value) => value,
                Err(error) => return text(error.to_string(), true),
            },
            other => other.clone(),
        }
    } else {
        match load_last_run() {
            Some(value) => value,
            None => return text("No last run and no result provided", true),
        }
    };
    let suite = arg_str(arguments, "suiteName");
    let xml = to_junit(
        &result,
        if suite.is_empty() {
            None
        } else {
            Some(suite.as_str())
        },
    );
    if arguments.get("inline") == Some(&Value::Bool(true)) {
        return text(xml, false);
    }
    let name = arg_str(arguments, "name");
    let name = if name.is_empty() {
        "junit".into()
    } else {
        name
    };
    match write_out_text(&xml, &name, ".xml") {
        Ok(path) => json_text(
            &json!({
                "path": path.display().to_string(),
                "failures": xml.matches("<failure").count()
            }),
            false,
        ),
        Err(error) => text(error, true),
    }
}

fn tool_last_run(arguments: &Value) -> Value {
    let Some(result) = load_last_run() else {
        return text("No last run yet. Call pulse_run_collection first.", true);
    };
    if arguments.get("full") == Some(&Value::Bool(true)) {
        json_text(&result, false)
    } else {
        json_text(&summarize_run_value(&result), false)
    }
}

fn tool_history_analytics(arguments: &Value) -> Value {
    let entries = match arguments.get("entries").or_else(|| arguments.get("history")) {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::String(raw)) => match serde_json::from_str::<Value>(raw) {
            Ok(Value::Array(items)) => items,
            Ok(Value::Object(map)) => map
                .get("history")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default(),
            Ok(_) | Err(_) => return text("entries must be a history JSON array", true),
        },
        Some(_) => return text("entries must be a history JSON array", true),
        None => return text("entries is required", true),
    };
    let top_n = arguments
        .get("topN")
        .or_else(|| arguments.get("top"))
        .and_then(|v| v.as_u64())
        .unwrap_or(3) as usize;
    let summary = summarize_history(&entries, top_n);
    if arguments.get("markdown") == Some(&Value::Bool(true)) {
        text(format_history_analytics_markdown(&summary), false)
    } else {
        match serde_json::to_value(&summary) {
            Ok(value) => json_text(&value, false),
            Err(error) => text(error.to_string(), true),
        }
    }
}

fn tool_grpc(arguments: &Value) -> Value {
    let action = arg_str(arguments, "action");
    let action = if action.is_empty() {
        "describe".to_string()
    } else {
        action
    };
    match action.as_str() {
        "describe" => {
            let url = arg_str(arguments, "url");
            if url.is_empty() {
                return text("url is required", true);
            }
            json_text(&describe_grpc_target(&url), false)
        }
        "status" => {
            let code = arguments
                .get("code")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            json_text(
                &json!({
                    "code": code,
                    "name": pulse_core::grpc_status_name(code),
                    "ok": pulse_core::is_grpc_ok(code),
                }),
                false,
            )
        }
        "trailers" => {
            let raw = arg_str(arguments, "raw");
            json_text(&pulse_core::parse_grpc_trailers(&raw), false)
        }
        other => text(format!("Unknown grpc action: {other}"), true),
    }
}

fn tool_validate_run(arguments: &Value) -> Value {
    if arguments.get("body").is_some() && arguments.get("schema").is_some() {
        let instance = match arguments.get("body") {
            Some(Value::String(raw)) => match serde_json::from_str(raw) {
                Ok(value) => value,
                Err(error) => return text(error.to_string(), true),
            },
            Some(value) => value.clone(),
            None => return text("body is required", true),
        };
        let schema = match arguments.get("schema") {
            Some(Value::String(raw)) => match serde_json::from_str(raw) {
                Ok(value) => value,
                Err(error) => return text(error.to_string(), true),
            },
            Some(value) => value.clone(),
            None => return text("schema is required", true),
        };
        let errors = validate_json_schema(&instance, &schema, "$");
        return if errors.is_empty() {
            text("ok", false)
        } else {
            text(errors.join("\n"), true)
        };
    }
    let result = if let Some(raw) = arguments.get("result") {
        match raw {
            Value::String(raw) => match serde_json::from_str(raw) {
                Ok(value) => value,
                Err(error) => return text(error.to_string(), true),
            },
            other => other.clone(),
        }
    } else {
        match load_last_run() {
            Some(value) => value,
            None => return text("No last run and no result provided", true),
        }
    };
    let mut reports = Vec::new();
    let mut skipped = 0u64;
    for step in result
        .get("steps")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        let name = step
            .pointer("/saved/name")
            .and_then(|v| v.as_str())
            .unwrap_or("step");
        let schema_raw = step
            .pointer("/saved/request/responseSchema")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if schema_raw.is_empty() {
            skipped += 1;
            continue;
        }
        let schema: Value = match serde_json::from_str(schema_raw) {
            Ok(value) => value,
            Err(error) => {
                reports.push(json!({ "name": name, "ok": false, "errors": [error.to_string()] }));
                continue;
            }
        };
        let body = step
            .pointer("/response/body")
            .cloned()
            .unwrap_or(Value::Null);
        let instance = match body {
            Value::String(raw) => serde_json::from_str(&raw).unwrap_or(Value::String(raw)),
            other => other,
        };
        let errors = validate_json_schema(&instance, &schema, "$");
        reports.push(json!({ "name": name, "ok": errors.is_empty(), "errors": errors }));
    }
    let ok = reports
        .iter()
        .all(|r| r.get("ok") == Some(&Value::Bool(true)));
    json_text(
        &json!({ "ok": ok, "skipped": skipped, "reports": reports }),
        !ok,
    )
}

fn tool_filter_sse(arguments: &Value) -> Value {
    let text_doc = arg_str(arguments, "text");
    if text_doc.is_empty() {
        return text("text is required", true);
    }
    let event = arg_str(arguments, "event");
    match parse_sse_text(&text_doc) {
        Ok(events) => {
            let filtered = if event.trim().is_empty() {
                events
            } else {
                filter_sse_events(&events, Some(&event))
                    .into_iter()
                    .cloned()
                    .collect()
            };
            json_text(
                &serde_json::to_value(filtered).unwrap_or(Value::Null),
                false,
            )
        }
        Err(error) => text(error, true),
    }
}

fn tool_route_agent(arguments: &Value) -> Value {
    let input = arg_str(arguments, "input");
    if input.trim().is_empty() {
        return text("input is required", true);
    }
    let intent = route_agent_input(&input);
    json_text(&serde_json::to_value(intent).unwrap_or(Value::Null), false)
}

fn tool_pretty_sorted(arguments: &Value) -> Value {
    let raw = arg_str(arguments, "raw");
    if raw.is_empty() {
        return text("raw is required", true);
    }
    text(pretty_any_sorted(&raw), false)
}

fn tool_logs(arguments: &Value) -> Value {
    if arguments.get("clear") == Some(&Value::Bool(true)) {
        pulse_log::clear_recent();
        return text("cleared", false);
    }
    if let Some(level) = arguments.get("level").and_then(|v| v.as_str()) {
        if matches!(level.trim().to_ascii_lowercase().as_str(), "off" | "none" | "silent") {
            pulse_log::set_level(None);
        } else if let Some(parsed) = pulse_log::parse_level_filter(level) {
            pulse_log::set_level(Some(parsed));
        } else {
            return text(format!("unknown log level: {level}"), true);
        }
    }
    let limit = arguments
        .get("limit")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);
    json_text(
        &json!({
            "level": pulse_log::current_level().map(|l| l.as_str()).unwrap_or("off"),
            "entries": pulse_log::recent_json(limit.or(Some(100))),
        }),
        false,
    )
}

pub(crate) async fn mock_start_on_port(arguments: &Value) -> Value {
    let delay_ms = arguments
        .get("delayMs")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let port = arguments
        .get("port")
        .and_then(|v| v.as_u64())
        .map(|v| v as u16);
    let routes: Result<Vec<MockRoute>, String> = if let Some(raw) = arguments.get("routes") {
        serde_json::from_value(raw.clone()).map_err(|error| error.to_string())
    } else {
        workspace_root().and_then(|root| {
            load_workspace(&root).map(|payload| routes_from_saved_requests(&payload.collections))
        })
    };
    let routes = match routes {
        Ok(routes) if !routes.is_empty() => routes,
        Ok(_) => return text("No mock routes (save response examples first)", true),
        Err(error) => return text(error, true),
    };
    match start_mock_server_on(routes, port, delay_ms).await {
        Ok(server) => {
            let handle = server.handle.clone();
            if let Ok(mut guard) = MOCK_STATE.lock() {
                *guard = Some(server);
            }
            json_text(&serde_json::to_value(handle).unwrap_or(Value::Null), false)
        }
        Err(error) => text(error, true),
    }
}
