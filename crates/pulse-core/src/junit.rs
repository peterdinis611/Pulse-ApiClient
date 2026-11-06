//! JUnit XML from collection run results.

use serde_json::Value;

fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Build JUnit XML from a collection-run JSON (or similar step list).
pub fn to_junit(result: &Value, suite_name: Option<&str>) -> String {
    let name = suite_name
        .filter(|s| !s.is_empty())
        .or_else(|| result.get("collectionName").and_then(|v| v.as_str()))
        .unwrap_or("pulse");
    let steps = result
        .get("steps")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut failures = 0usize;
    let mut cases = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        let case_name = step
            .pointer("/saved/name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let case_name = if case_name.is_empty() {
            format!("step-{}", index + 1)
        } else {
            case_name
        };
        let elapsed = step
            .pointer("/response/elapsedMs")
            .and_then(|v| v.as_f64().or_else(|| v.as_u64().map(|n| n as f64)))
            .unwrap_or(0.0)
            / 1000.0;
        let error = step.get("error").and_then(|v| v.as_str());
        let failed = step
            .pointer("/testResults/failed")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if error.is_some() || failed > 0 {
            failures += 1;
            let message = error.unwrap_or("assertion failed");
            let details = if let Some(err) = error {
                err.to_string()
            } else {
                step.pointer("/testResults/results")
                    .and_then(|v| v.as_array())
                    .map(|items| {
                        items
                            .iter()
                            .filter(|item| item.get("passed") != Some(&Value::Bool(true)))
                            .map(|item| {
                                format!(
                                    "{}: {}",
                                    item.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                                    item.get("error").and_then(|v| v.as_str()).unwrap_or("")
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default()
            };
            cases.push(format!(
                "    <testcase name=\"{}\" time=\"{:.3}\">\n      <failure message=\"{}\">{}</failure>\n    </testcase>",
                esc(&case_name),
                elapsed,
                esc(message),
                esc(&details)
            ));
        } else {
            cases.push(format!(
                "    <testcase name=\"{}\" time=\"{:.3}\"/>",
                esc(&case_name),
                elapsed
            ));
        }
    }
    let mut xml = Vec::new();
    xml.push("<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string());
    xml.push(format!(
        "<testsuite name=\"{}\" tests=\"{}\" failures=\"{failures}\">",
        esc(name),
        steps.len()
    ));
    xml.extend(cases);
    xml.push("</testsuite>".into());
    xml.push(String::new());
    xml.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn emits_failure() {
        let result = json!({
            "collectionName": "demo",
            "steps": [{
                "saved": { "name": "Get" },
                "error": "boom",
                "response": { "elapsedMs": 12 }
            }]
        });
        let xml = to_junit(&result, None);
        assert!(xml.contains("<failure"));
        assert!(xml.contains("boom"));
    }
}
