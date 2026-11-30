//! A starting point for a workflow: it asks the time connector what time it
//! is, greets with the answer, and falls back to a plain message if that
//! fails. Rename it, then replace each step with your own.
//!
//! A step is a function that returns a `Result`: `Ok` takes the ok path of
//! the manifest, `Err` the error path. Each says what to call next (the
//! host makes the calls, in parallel if there are several, and gives each
//! result to the step named in `then`) or ends the branch with a value. A
//! workflow has no network: it only handles results.
//!
//! `retries` in a step's manifest entry (here 1, at most 3) makes a call the
//! step asked for again when it fails, after one second, two and four, before
//! the error goes to `catch`. A step may also wait: `Next::new().wait("paid",
//! "ship").timeout(300).catch("refund")` parks the branch until the event
//! `paid` is sent to the run (the `sendEvent` tool), `Next::new().sleep(60,
//! "ship")` until a minute has passed.

use mesher_sdk::workflow::{self, Next, Step, StepFn, StepResult};
use mesher_sdk::{Connector, ConnectorError, ToolRequest, ToolResponse};
use serde_json::json;

mesher_sdk::manifest!("manifest.json");

/// The workflow.
#[derive(Debug)]
pub struct Starter;

/// The step functions the manifest names.
const STEPS: &[(&str, StepFn)] = &[("fetch", fetch), ("greet", greet), ("fallback", fallback)];

impl Connector for Starter {
    fn call_tool(request: ToolRequest) -> Result<ToolResponse, ConnectorError> {
        workflow::route(&request, STEPS)
    }
}

mesher_sdk::export_connector!(Starter);

/// The first step gets the run's input.
#[allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]
fn fetch(step: Step) -> StepResult {
    let zone = step.run.input["timeZone"].as_str().unwrap_or("UTC");
    Ok(Next::new()
        .call("time", "now", json!({"timeZone": zone}), "greet")
        .catch("fallback"))
}

/// The call went well: its result is the time.
#[allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]
fn greet(step: Step) -> StepResult {
    let time = step.result["iso"].as_str().unwrap_or("now");
    Ok(Next::done(
        json!({"greeting": format!("Hello! It is {time}.")}),
    ))
}

/// The call failed: the error path got its message.
#[allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]
fn fallback(step: Step) -> StepResult {
    let why = step.error.unwrap_or_default();
    Ok(Next::done(json!({"greeting": "Hello!", "note": why})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[allow(clippy::needless_pass_by_value)]
    fn run(tool: &str, result: Value, error: Option<&str>) -> Value {
        let body = json!({
            "run": {"id": "r", "input": {"timeZone": "Europe/Berlin"}},
            "step": tool,
            "result": result,
            "error": error,
            "state": null
        });
        let request = ToolRequest {
            tool: tool.into(),
            body: body.to_string(),
            ..ToolRequest::default()
        };
        let response = Starter::call_tool(request).unwrap();
        serde_json::from_str(&response.structured.unwrap()).unwrap()
    }

    #[test]
    fn asks_for_the_time_in_the_zone_of_the_input() {
        let out = run("fetch", Value::Null, None);
        assert_eq!(out["status"], "ok");
        assert_eq!(out["calls"][0]["tool"], "now");
        assert_eq!(out["calls"][0]["input"]["timeZone"], "Europe/Berlin");
        assert_eq!(out["calls"][0]["then"], "greet");
        assert_eq!(out["calls"][0]["catch"], "fallback");
    }

    #[test]
    fn greets_with_the_time_or_without_it() {
        let out = run("greet", json!({"iso": "2026-10-10T12:00:00Z"}), None);
        assert_eq!(
            out["done"]["greeting"],
            "Hello! It is 2026-10-10T12:00:00Z."
        );
        let out = run("fallback", Value::Null, Some("no clock"));
        assert_eq!(out["done"]["note"], "no clock");
        assert_eq!(
            run("greet", json!({}), None)["done"]["greeting"],
            "Hello! It is now."
        );
        assert_eq!(run("fallback", Value::Null, None)["done"]["note"], "");
    }

    #[test]
    fn manifest_is_embedded() {
        assert!(MANIFEST.contains("\"name\": \"example-workflow\""));
    }
}
