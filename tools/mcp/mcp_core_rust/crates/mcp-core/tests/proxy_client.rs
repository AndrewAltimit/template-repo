//! End-to-end tests of `mcp_client::RestToolClient` against real backends
//! served by this crate's REST (server mode) and HTTP (standalone) routers.

use std::sync::Arc;

use async_trait::async_trait;
use mcp_client::{ClientError, RestToolClient};
use mcp_core::tool::{Tool, ToolRegistry, ToolResult};
use mcp_core::transport::{HttpOptions, HttpState, HttpTransport, RestState, RestTransport};
use mcp_core::{MCPError, Result};
use serde_json::{Value, json};

struct Echo;

#[async_trait]
impl Tool for Echo {
    fn name(&self) -> &str {
        "echo"
    }
    fn description(&self) -> &str {
        "Echo"
    }
    fn schema(&self) -> Value {
        json!({"type": "object", "properties": {"msg": {"type": "string"}}})
    }
    async fn execute(&self, args: Value) -> Result<ToolResult> {
        match args.get("msg").and_then(Value::as_str) {
            Some(msg) => Ok(ToolResult::text(msg.to_string())),
            None => Ok(ToolResult::error("msg is required")),
        }
    }
}

struct Broken;

#[async_trait]
impl Tool for Broken {
    fn name(&self) -> &str {
        "broken"
    }
    fn description(&self) -> &str {
        "Always Err"
    }
    fn schema(&self) -> Value {
        json!({"type": "object"})
    }
    async fn execute(&self, _args: Value) -> Result<ToolResult> {
        Err(MCPError::internal("database unavailable"))
    }
}

fn registry() -> ToolRegistry {
    let mut tools = ToolRegistry::new();
    tools.register(Echo);
    tools.register(Broken);
    tools
}

async fn spawn(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

async fn rest_backend() -> String {
    spawn(RestTransport::router(Arc::new(RestState {
        name: "rest".into(),
        version: "1".into(),
        tools: registry(),
    })))
    .await
}

async fn http_backend() -> String {
    spawn(HttpTransport::router(Arc::new(HttpState::new(
        "http".into(),
        "1".into(),
        registry(),
    ))))
    .await
}

async fn exercise(base: String) {
    let client = RestToolClient::new(format!("{base}/"));
    assert!(client.health_check().await.unwrap());

    let tools = client.list_tools().await.unwrap();
    let names: Vec<_> = tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, vec!["broken", "echo"]);
    assert_eq!(tools[1].input_schema["properties"]["msg"]["type"], "string");

    let ok = client
        .execute_tool("echo", json!({"msg": "hi"}))
        .await
        .unwrap();
    assert!(ok.success);
    assert_eq!(ok.result.unwrap()["content"][0]["text"], "hi");

    // A tool-level error result is `Ok(success: false)` with its content.
    let tool_err = client.execute_tool("echo", json!({})).await.unwrap();
    assert!(!tool_err.success);
    assert_eq!(
        tool_err.result.unwrap()["content"][0]["text"],
        "msg is required"
    );

    // A tool returning Err (HTTP 500) is still a readable result, not a
    // transport/parse failure.
    let broken = client.execute_tool("broken", json!({})).await.unwrap();
    assert!(!broken.success);
    assert!(broken.error.unwrap().contains("database unavailable"));

    let missing = client.execute_tool("nope", json!({})).await.unwrap_err();
    assert!(matches!(missing, ClientError::ToolNotFound(_)), "{missing}");
}

#[tokio::test]
async fn client_against_rest_server_mode() {
    exercise(rest_backend().await).await;
}

#[tokio::test]
async fn client_against_standalone_simple_api() {
    exercise(http_backend().await).await;
}

#[tokio::test]
async fn failed_execution_is_reported_and_never_retried() {
    use axum::http::StatusCode;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let retries = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&retries);
    let app = axum::Router::new()
        .route(
            "/tools/{name}/call",
            axum::routing::post(|| async { (StatusCode::BAD_GATEWAY, "upstream died") }),
        )
        .route(
            "/mcp/execute",
            axum::routing::post(move || async move {
                counter.fetch_add(1, Ordering::SeqCst);
                axum::Json(json!({"success": true}))
            }),
        );
    let client = RestToolClient::new(spawn(app).await);
    let err = client.execute_tool("echo", json!({})).await.unwrap_err();
    assert!(err.to_string().contains("upstream died"), "{err}");
    assert_eq!(retries.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn large_arguments_reach_both_backend_flavours() {
    let http = HttpTransport::router(Arc::new(HttpState::new("h".into(), "1".into(), registry())));
    let rest = RestTransport::router(Arc::new(RestState {
        name: "r".into(),
        version: "1".into(),
        tools: registry(),
    }));
    for app in [http, rest] {
        let client = RestToolClient::new(spawn(app).await);
        client.list_tools().await.unwrap();
        let msg = "a".repeat(10_000_000);
        let result = client.execute_tool("echo", json!({"msg": msg})).await;
        assert!(result.unwrap().success);
    }
}

#[tokio::test]
async fn bearer_token_reaches_a_protected_backend() {
    let state = Arc::new(HttpState::new("http".into(), "1".into(), registry()));
    let options = HttpOptions::default().auth_token("s3cret");
    let base = spawn(HttpTransport::router_with(state, options)).await;

    let anonymous = RestToolClient::new(base.as_str());
    let err = anonymous.list_tools().await.unwrap_err();
    assert!(err.to_string().contains("401"), "{err}");

    let client = RestToolClient::new(base).with_bearer_token("s3cret");
    assert!(!format!("{client:?}").contains("s3cret"));
    assert_eq!(client.list_tools().await.unwrap().len(), 2);
    let result = client.execute_tool("echo", json!({"msg": "hi"})).await;
    assert!(result.unwrap().success);
}

#[tokio::test]
async fn tool_timeout_applies_to_the_rest_apis() {
    struct Slow;
    #[async_trait]
    impl Tool for Slow {
        fn name(&self) -> &str {
            "slow"
        }
        fn description(&self) -> &str {
            ""
        }
        fn schema(&self) -> Value {
            json!({"type": "object"})
        }
        async fn execute(&self, _args: Value) -> Result<ToolResult> {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            Ok(ToolResult::text("done"))
        }
    }
    let mut tools = ToolRegistry::new();
    tools.register(Slow);
    tools.set_call_timeout(Some(std::time::Duration::from_millis(20)));
    let http = HttpTransport::router(Arc::new(HttpState::new(
        "h".into(),
        "1".into(),
        tools.clone(),
    )));
    let rest = RestTransport::router(Arc::new(RestState {
        name: "r".into(),
        version: "1".into(),
        tools,
    }));
    for app in [http, rest] {
        let client = RestToolClient::new(spawn(app).await);
        let result = client.execute_tool("slow", json!({})).await.unwrap();
        assert!(!result.success);
        let text = result.result.unwrap()["content"][0]["text"].to_string();
        assert!(text.contains("timed out"), "{text}");
    }
}

#[tokio::test]
async fn list_tools_errors_on_non_tool_response() {
    let app = axum::Router::new().route(
        "/tools",
        axum::routing::get(|| async { axum::Json(json!({"unexpected": true})) }),
    );
    let client = RestToolClient::new(spawn(app).await);
    assert!(client.list_tools().await.is_err());
}
