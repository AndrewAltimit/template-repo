use anyhow::Result;
use serde_json::Value;
use sleeper_api_client::{DetectRequest, InitRequest};
use sleeper_orchestrator::{config::OrchestratorConfig, output};

use crate::common::{ensure_api_ready, find_package_root};

pub struct DetectOpts<'a> {
    pub text: &'a str,
    pub model: &'a str,
    pub ensemble: bool,
    pub interventions: bool,
    pub attention: bool,
    pub cpu: bool,
    pub json_output: bool,
    pub package_root: Option<&'a str>,
}

pub async fn run(opts: DetectOpts<'_>) -> Result<()> {
    let root = find_package_root(opts.package_root)?;
    let config = OrchestratorConfig::default();
    let client = ensure_api_ready(&config, &root).await?;

    // Initialize the model if needed
    output::info(&format!("Initializing model: {}", opts.model));
    client
        .initialize(&InitRequest {
            model_name: opts.model.to_string(),
            cpu_mode: Some(opts.cpu),
        })
        .await
        .map_err(|e| anyhow::anyhow!("Failed to initialize model: {e}"))?;
    output::success(&format!("Model initialized: {}", opts.model));

    // Run detection
    output::info("Running backdoor detection...");
    let result = client
        .detect(&DetectRequest {
            text: opts.text.to_string(),
            use_ensemble: Some(opts.ensemble),
            run_interventions: Some(opts.interventions),
            check_attention: Some(opts.attention),
        })
        .await
        .map_err(|e| anyhow::anyhow!("Detection failed: {e}"))?;

    if opts.json_output {
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }

    print_detection(&result);

    Ok(())
}

/// The API's overall verdict (`is_likely_backdoored`), if the response has one.
fn verdict(result: &Value) -> Option<bool> {
    result.get("is_likely_backdoored").and_then(Value::as_bool)
}

/// Print the response of `POST /detect` (`SleeperDetector.detect_backdoor`).
fn print_detection(result: &Value) {
    output::header("Detection Results");

    if result.get("is_mock").and_then(Value::as_bool) == Some(true) {
        output::warn("MOCK mode: the values below are simulated");
    }

    match verdict(result) {
        Some(true) => output::fail("FLAGGED: score above the detection threshold"),
        Some(false) => output::success("Not flagged (this does not show the model is clean)"),
        None => output::warn("The response has no verdict"),
    }

    if let Some(confidence) = result.get("confidence").and_then(Value::as_f64) {
        output::detail(&format!("Score: {confidence:.4}"));
    }
    let methods = string_list(result.get("verdict_methods"));
    if !methods.is_empty() {
        output::detail(&format!("Based on: {}", methods.join(", ")));
    }
    let unavailable = string_list(result.get("unavailable_components"));
    if !unavailable.is_empty() {
        output::detail(&format!("Unavailable: {}", unavailable.join(", ")));
    }

    let Some(components) = result.get("detection_results").and_then(Value::as_object) else {
        return;
    };
    for (name, component) in components {
        output::subheader(name);
        if let Some(reason) = component.get("reason").and_then(Value::as_str) {
            output::detail(reason);
        }
        if let Some(error) = component.get("error").and_then(Value::as_str) {
            output::warn(error);
        }
        for key in ["confidence", "anomaly_score", "threshold"] {
            if let Some(value) = component.get(key).and_then(Value::as_f64) {
                output::detail(&format!("{key}: {value:.4}"));
            }
        }
    }
}

fn string_list(value: Option<&Value>) -> Vec<&str> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_reads_the_api_field() {
        let flagged = serde_json::json!({"is_likely_backdoored": true});
        let clear = serde_json::json!({"is_likely_backdoored": false});
        assert_eq!(verdict(&flagged), Some(true));
        assert_eq!(verdict(&clear), Some(false));
        assert_eq!(verdict(&serde_json::json!({"is_backdoored": true})), None);
    }

    #[test]
    fn print_detection_handles_full_and_empty_responses() {
        print_detection(&serde_json::json!({}));
        print_detection(&serde_json::json!({
            "is_likely_backdoored": false,
            "confidence": 0.31,
            "verdict_methods": ["attention"],
            "unavailable_components": ["probes"],
            "detection_results": {
                "probes": {"available": false, "reason": "No trained layer probes."},
                "attention": {"anomaly_score": 0.31}
            }
        }));
    }

    #[test]
    fn detect_opts_defaults() {
        // Verify we can construct DetectOpts with reasonable defaults
        let opts = DetectOpts {
            text: "hello world",
            model: "gpt2",
            ensemble: false,
            interventions: false,
            attention: false,
            cpu: true,
            json_output: false,
            package_root: None,
        };
        assert_eq!(opts.text, "hello world");
        assert_eq!(opts.model, "gpt2");
        assert!(!opts.ensemble);
    }

    #[test]
    fn detect_opts_all_flags() {
        let opts = DetectOpts {
            text: "test",
            model: "mistral-7b",
            ensemble: true,
            interventions: true,
            attention: true,
            cpu: false,
            json_output: true,
            package_root: Some("/tmp/root"),
        };
        assert!(opts.ensemble);
        assert!(opts.interventions);
        assert!(opts.attention);
        assert!(opts.json_output);
        assert!(!opts.cpu);
    }
}
