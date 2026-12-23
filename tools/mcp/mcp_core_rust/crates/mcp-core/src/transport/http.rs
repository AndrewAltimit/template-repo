//! HTTP transport implementation using Axum.
//!
//! Serves the MCP Streamable HTTP transport plus a few convenience endpoints:
//!
//! | Endpoint | Method | Purpose |
//! |----------|--------|---------|
//! | `/mcp`, `/messages`, `/mcp/rpc` | POST | JSON-RPC (single message or batch) |
//! | `/mcp`, `/messages` | DELETE | Terminate the session named by `Mcp-Session-Id` |
//! | `/mcp` | GET | `405`: this server does not offer a standalone SSE stream |
//! | `/messages` | GET | Server info JSON (`405` when an SSE stream is requested) |
//! | `/health` | GET | Health check |
//! | `/mcp/tools` | GET | Tool list (simple API) |
//! | `/mcp/execute`, `/tools/execute` | POST | Execute a tool (simple API) |
//! | `/.well-known/mcp`, `/mcp/capabilities` | GET | Discovery |
//! | `/mcp/initialize` | POST | Create a session (simple API) |
//!
//! JSON-RPC POST semantics: a body containing only notifications/responses is
//! answered with `202 Accepted` and no body; unparseable JSON with `400` and a
//! JSON-RPC Parse error; otherwise `200` with the response(s). A `tools/call`
//! that asks for progress is answered with an event stream (notifications, then
//! the response) if the client accepts one. Closing the connection cancels the
//! request.
//!
//! Two protocol families share the endpoint:
//!
//! - Handshake revisions: `initialize` issues an `Mcp-Session-Id`. The header
//!   is optional afterwards, but an unknown id gets `404` so the client starts
//!   a new session, and an unknown `MCP-Protocol-Version` gets `400`.
//! - `2026-07-28`: no sessions. The `MCP-Protocol-Version`, `Mcp-Method`,
//!   `Mcp-Name` and `Mcp-Param-*` headers must match the body (`400`
//!   otherwise), and unknown methods get `404`.
//!
//! Every endpoint sits behind the `Origin` check, optional bearer
//! authentication and body limit described in [`crate::transport::options`].

use axum::{
    Router,
    body::Bytes,
    extract::{Json, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use futures::Stream;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::debug;

use crate::context::ClientChannel;
use crate::error::{JsonRpcErrorCode, MCPError};
use crate::jsonrpc::JsonRpcResponse;
use crate::session::SessionManager;
use crate::stateless::{self, Era};
use crate::tool::ToolRegistry;
use crate::transport::handler::{MCPHandler, response_value};
use crate::transport::options::HttpOptions;

/// Session header defined by the Streamable HTTP transport.
const SESSION_HEADER: &str = "mcp-session-id";

/// Error code for an unknown session, as used by the official SDKs (clients
/// recognise the pair `404` and `-32001`).
const SESSION_NOT_FOUND: i32 = -32001;

/// Shared state for HTTP handlers
pub struct HttpState {
    /// The shared MCP protocol handler
    pub handler: MCPHandler,
}

impl HttpState {
    /// Create a new HTTP state.
    pub fn new(name: String, version: String, tools: ToolRegistry) -> Self {
        Self {
            handler: MCPHandler::new(name, version, tools),
        }
    }

    /// Create HTTP state around an already-configured handler (e.g. one with
    /// instructions or a tool timeout).
    pub fn from_handler(handler: MCPHandler) -> Self {
        Self { handler }
    }

    /// Get the server name.
    pub fn name(&self) -> &str {
        &self.handler.name
    }

    /// Get the server version.
    pub fn version(&self) -> &str {
        &self.handler.version
    }

    /// Get the session manager.
    pub fn sessions(&self) -> &SessionManager {
        &self.handler.sessions
    }
}

/// HTTP transport for MCP server
pub struct HttpTransport;

impl HttpTransport {
    /// Create an Axum router with all MCP endpoints and
    /// [`HttpOptions::from_env`]
    pub fn router(state: Arc<HttpState>) -> Router {
        Self::router_with(state, HttpOptions::from_env())
    }

    /// Create an Axum router with all MCP endpoints and explicit options
    pub fn router_with(state: Arc<HttpState>, options: HttpOptions) -> Router {
        let router = Router::new()
            // Health check
            .route("/health", get(health_handler))
            // MCP tool operations (simple API)
            .route("/mcp/tools", get(list_tools_handler))
            .route("/mcp/execute", post(execute_tool_handler))
            .route("/tools/execute", post(execute_tool_handler)) // Legacy
            // MCP protocol discovery
            .route("/.well-known/mcp", get(discovery_handler))
            .route("/mcp/initialize", post(initialize_simple_handler))
            .route("/mcp/capabilities", get(capabilities_handler))
            // Streamable HTTP transport
            .route(
                "/messages",
                get(messages_get_handler)
                    .post(jsonrpc_handler)
                    .delete(delete_session_handler),
            )
            .route(
                "/mcp",
                get(mcp_get_handler)
                    .post(jsonrpc_handler)
                    .delete(delete_session_handler),
            )
            .route("/mcp/rpc", post(jsonrpc_handler))
            .with_state(state);
        options.apply(router)
    }
}

// ============================================================================
// Response types
// ============================================================================

/// Health check response
#[derive(Serialize, Deserialize)]
struct HealthResponse {
    status: String,
    server: String,
    version: String,
}

/// Tool execution request (simple API)
#[derive(Deserialize)]
struct ToolRequest {
    tool: String,
    #[serde(default)]
    arguments: Option<Value>,
    #[serde(default)]
    parameters: Option<Value>,
}

impl ToolRequest {
    fn into_args(self) -> Value {
        self.arguments
            .or(self.parameters)
            .unwrap_or_else(|| json!({}))
    }
}

/// Tool execution response (simple API)
#[derive(Serialize)]
struct ToolResponse {
    success: bool,
    result: Option<Value>,
    error: Option<String>,
}

// ============================================================================
// Handlers
// ============================================================================

async fn health_handler(State(state): State<Arc<HttpState>>) -> impl IntoResponse {
    Json(HealthResponse {
        status: "healthy".to_string(),
        server: state.name().to_string(),
        version: state.version().to_string(),
    })
}

async fn list_tools_handler(State(state): State<Arc<HttpState>>) -> impl IntoResponse {
    let tools: Vec<_> = state
        .handler
        .tools
        .list()
        .into_iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "parameters": t.input_schema,
            })
        })
        .collect();

    Json(json!({ "tools": tools }))
}

async fn execute_tool_handler(
    State(state): State<Arc<HttpState>>,
    Json(request): Json<ToolRequest>,
) -> impl IntoResponse {
    let name = request.tool.clone();
    // Same panic boundary and timeout as the JSON-RPC path.
    match state.handler.tools.call(&name, request.into_args()).await {
        Ok(result) => (
            StatusCode::OK,
            Json(ToolResponse {
                success: !result.is_error,
                result: Some(json!(result)),
                error: None,
            }),
        ),
        Err(MCPError::ToolNotFound(_)) => (
            StatusCode::NOT_FOUND,
            Json(ToolResponse {
                success: false,
                result: None,
                error: Some(format!("Tool '{name}' not found")),
            }),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ToolResponse {
                success: false,
                result: None,
                error: Some(e.to_string()),
            }),
        ),
    }
}

async fn discovery_handler(State(state): State<Arc<HttpState>>) -> impl IntoResponse {
    Json(json!({
        "mcp_version": "1.0",
        "server_name": state.name(),
        "server_version": state.version(),
        "protocol_versions": crate::jsonrpc::all_protocol_versions(),
        "capabilities": {
            "tools": true,
            "prompts": false,
            "resources": false,
        },
        "endpoints": {
            "tools": "/mcp/tools",
            "execute": "/mcp/execute",
            "initialize": "/mcp/initialize",
            "capabilities": "/mcp/capabilities",
            "jsonrpc": "/mcp",
        }
    }))
}

async fn initialize_simple_handler(
    State(state): State<Arc<HttpState>>,
    Json(_request): Json<Value>,
) -> impl IntoResponse {
    // Create and register session with the session manager
    let session_id = state.sessions().create_session("simple-api").await;

    Json(json!({
        "session_id": session_id,
        "server": {
            "name": state.name(),
            "version": state.version(),
        },
        "capabilities": {
            "tools": true,
            "prompts": false,
            "resources": false,
        }
    }))
}

async fn capabilities_handler(State(state): State<Arc<HttpState>>) -> impl IntoResponse {
    let tool_names = state.handler.tools.names();

    Json(json!({
        "capabilities": {
            "tools": {
                "list": tool_names,
                "count": tool_names.len(),
            },
            "prompts": {
                "supported": false,
            },
            "resources": {
                "supported": false,
            }
        }
    }))
}

fn wants_event_stream(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.contains("text/event-stream"))
}

/// `405 Method Not Allowed`: the Streamable HTTP spec's answer to a GET when
/// the server does not offer a server-to-client SSE stream. Clients (e.g. the
/// official SDKs) treat this as "no stream" and carry on with POST.
fn sse_not_supported() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST, DELETE")],
    )
        .into_response()
}

async fn mcp_get_handler() -> Response {
    sse_not_supported()
}

async fn messages_get_handler(State(state): State<Arc<HttpState>>, headers: HeaderMap) -> Response {
    if wants_event_stream(&headers) {
        return sse_not_supported();
    }
    Json(json!({
        "protocol": "mcp",
        "version": "1.0",
        "server": {
            "name": state.name(),
            "version": state.version(),
            "description": format!("{} MCP Server", state.name()),
        },
        "transport": {
            "type": "streamable-http",
            "endpoint": "/messages",
        }
    }))
    .into_response()
}

fn session_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get(SESSION_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn method_of(message: &Value) -> Option<&str> {
    message.get("method").and_then(Value::as_str)
}

fn is_initialize(message: &Value) -> bool {
    method_of(message) == Some("initialize") && message.get("id").is_some()
}

/// Whether the client asked for progress on this `tools/call`.
fn wants_progress(message: &Value) -> bool {
    method_of(message) == Some("tools/call")
        && message
            .pointer("/params/_meta/progressToken")
            .is_some_and(|t| !t.is_null())
}

/// The request id to echo in a transport-level error (`null` if unusable).
fn reply_id(message: &Value) -> Value {
    message
        .get("id")
        .filter(|id| id.is_string() || id.is_number())
        .cloned()
        .unwrap_or(Value::Null)
}

/// JSON-RPC over HTTP POST (Streamable HTTP transport).
async fn jsonrpc_handler(
    State(state): State<Arc<HttpState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let session_id = session_from_headers(&headers);
    debug!(
        "JSON-RPC POST: session={:?}, {} bytes",
        session_id,
        body.len()
    );

    // Parse the body ourselves so bad JSON (or a missing Content-Type) gets a
    // JSON-RPC Parse error instead of axum's plain-text rejection.
    let message = match serde_json::from_slice::<Value>(&body) {
        Ok(message) => message,
        Err(_) => {
            let resp = state.handler.handle_raw(&body, None).await;
            return json_response(StatusCode::BAD_REQUEST, resp.unwrap_or(Value::Null), None);
        },
    };

    let era = match stateless::check_http(&headers, &message, &state.handler.tools) {
        Ok(era) => era,
        Err(e) => {
            let resp = response_value(JsonRpcResponse::error(reply_id(&message), e));
            return json_response(StatusCode::BAD_REQUEST, resp, None);
        },
    };

    let session_id = match session_id {
        // The stateless revision has no sessions; a stray header is ignored.
        _ if era == Era::Stateless => None,
        Some(sid) if state.sessions().exists(&sid).await => Some(sid),
        // Issue a session id when a client initializes without a live one.
        _ if is_initialize(&message) => Some(
            state
                .sessions()
                .create_session(crate::jsonrpc::LATEST_PROTOCOL_VERSION)
                .await,
        ),
        // Terminated, evicted, or issued before a restart: the client must be
        // told, so that it initializes again.
        Some(_) => {
            let resp = json!({
                "jsonrpc": crate::jsonrpc::JSONRPC_VERSION,
                "id": reply_id(&message),
                "error": {"code": SESSION_NOT_FOUND, "message": "Session not found"}
            });
            return json_response(StatusCode::NOT_FOUND, resp, None);
        },
        None => None,
    };

    let subscribing = era == Era::Stateless && method_of(&message) == Some("subscriptions/listen");
    if wants_event_stream(&headers) && (subscribing || wants_progress(&message)) {
        let stream = event_stream(state, message, session_id.clone());
        let mut response = Sse::new(stream)
            .keep_alive(KeepAlive::default())
            .into_response();
        // Ask reverse proxies not to buffer the events.
        response.headers_mut().insert(
            HeaderName::from_static("x-accel-buffering"),
            HeaderValue::from_static("no"),
        );
        return with_session(response, session_id);
    }
    if subscribing {
        return StatusCode::NOT_ACCEPTABLE.into_response();
    }

    match state
        .handler
        .handle_message(message, session_id.as_deref())
        .await
    {
        Some(resp) => {
            let method_not_found = resp["error"]["code"] == JsonRpcErrorCode::MethodNotFound.code();
            let status = if era == Era::Stateless && method_not_found {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::OK
            };
            json_response(status, resp, session_id)
        },
        // Only notifications/responses: acknowledged, no body.
        None => with_session(StatusCode::ACCEPTED.into_response(), session_id),
    }
}

/// Process `message`, yielding the notifications it produces and finally its
/// response, each as one server-sent event.
///
/// The request runs inside the stream, so when the client disconnects and the
/// stream is dropped, the request is cancelled.
fn event_stream(
    state: Arc<HttpState>,
    message: Value,
    session_id: Option<String>,
) -> impl Stream<Item = Result<Event, Infallible>> + Send {
    let (notifier, notifications) = mpsc::unbounded_channel::<String>();
    let request = async move {
        let channel = ClientChannel {
            notifier,
            closing: state.handler.closing(),
        };
        state
            .handler
            .handle_message_with(message, session_id.as_deref(), Some(&channel))
            .await
    };
    let start = (Some(Box::pin(request)), notifications, VecDeque::new());

    futures::stream::unfold(
        start,
        |(mut request, mut notifications, mut pending)| async move {
            if let Some(running) = request.as_mut() {
                tokio::select! {
                    biased;
                    Some(line) = notifications.recv() => pending.push_back(line),
                    response = running => {
                        // Whatever was queued before the response precedes it.
                        while let Ok(line) = notifications.try_recv() {
                            pending.push_back(line);
                        }
                        pending.extend(response.map(|r| r.to_string()));
                        request = None;
                    },
                }
            }
            let line = pending.pop_front()?;
            let event = Event::default().data(line);
            Some((Ok(event), (request, notifications, pending)))
        },
    )
}

/// Explicit session termination (`DELETE` with `Mcp-Session-Id`).
async fn delete_session_handler(
    State(state): State<Arc<HttpState>>,
    headers: HeaderMap,
) -> StatusCode {
    match session_from_headers(&headers) {
        None => StatusCode::BAD_REQUEST,
        Some(sid) => match state.sessions().remove(&sid).await {
            Some(_) => {
                debug!("Session terminated by client: {}", sid);
                StatusCode::NO_CONTENT
            },
            None => StatusCode::NOT_FOUND,
        },
    }
}

fn with_session(mut response: Response, session_id: Option<String>) -> Response {
    if let Some(value) = session_id.and_then(|sid| HeaderValue::from_str(&sid).ok()) {
        response
            .headers_mut()
            .insert(HeaderName::from_static(SESSION_HEADER), value);
    }
    response
}

fn json_response(status: StatusCode, value: Value, session_id: Option<String>) -> Response {
    with_session((status, Json(value)).into_response(), session_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool::ToolResult;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// The counter records executions dropped before they finished.
    #[derive(Default)]
    struct TestTool(Arc<AtomicUsize>);

    struct CountDrop(Arc<AtomicUsize>);
    impl Drop for CountDrop {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn scopeguard(count: &Arc<AtomicUsize>) -> CountDrop {
        CountDrop(Arc::clone(count))
    }

    #[async_trait]
    impl crate::tool::Tool for TestTool {
        fn name(&self) -> &str {
            "test_tool"
        }
        fn description(&self) -> &str {
            "A test tool"
        }
        fn schema(&self) -> Value {
            json!({
                "type": "object",
                "properties": {}
            })
        }
        async fn execute(&self, args: Value) -> crate::error::Result<ToolResult> {
            if args.get("panic").is_some() {
                panic!("http boom");
            }
            if let Some(ms) = args.get("sleep_ms").and_then(Value::as_u64) {
                crate::context::report_progress(1.0, Some(2.0), None);
                crate::context::report_progress(2.0, Some(2.0), None);
                let guard = scopeguard(&self.0);
                tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                std::mem::forget(guard);
            }
            Ok(ToolResult::text("test result"))
        }
    }

    fn server() -> (axum_test::TestServer, Arc<HttpState>) {
        let mut tools = ToolRegistry::new();
        tools.register(TestTool::default());
        let state = Arc::new(HttpState::new(
            "test-server".to_string(),
            "1.0.0".to_string(),
            tools,
        ));
        let app = HttpTransport::router_with(Arc::clone(&state), HttpOptions::default());
        (axum_test::TestServer::new(app), state)
    }

    #[tokio::test]
    async fn test_health_endpoint() {
        let (client, _) = server();

        let response = client.get("/health").await;
        response.assert_status_ok();

        let body: HealthResponse = response.json();
        assert_eq!(body.status, "healthy");
        assert_eq!(body.server, "test-server");
    }

    #[tokio::test]
    async fn initialize_issues_session_and_records_version() {
        let (client, state) = server();
        let response = client
            .post("/mcp")
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": "2025-06-18", "clientInfo": {"name": "t"}}}))
            .await;
        response.assert_status_ok();
        let sid = response
            .headers()
            .get(SESSION_HEADER)
            .expect("session header")
            .to_str()
            .unwrap()
            .to_string();
        let body: Value = response.json();
        assert_eq!(body["result"]["protocolVersion"], "2025-06-18");
        let session = state.sessions().get(&sid).await.unwrap();
        assert_eq!(session.protocol_version, "2025-06-18");

        // Terminate it.
        let response = client
            .delete("/mcp")
            .add_header(SESSION_HEADER, sid.as_str())
            .await;
        response.assert_status(StatusCode::NO_CONTENT);
        assert!(!state.sessions().exists(&sid).await);
        let response = client
            .delete("/mcp")
            .add_header(SESSION_HEADER, sid.as_str())
            .await;
        response.assert_status(StatusCode::NOT_FOUND);
        client
            .delete("/mcp")
            .await
            .assert_status(StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn unknown_session_is_404_until_the_client_initializes_again() {
        let (client, state) = server();
        let list = json!({"jsonrpc": "2.0", "id": 5, "method": "tools/list"});
        let response = client
            .post("/mcp")
            .add_header(SESSION_HEADER, "gone")
            .json(&list)
            .await;
        response.assert_status(StatusCode::NOT_FOUND);
        let body: Value = response.json();
        assert_eq!(body["error"]["code"], -32001);
        assert_eq!(body["id"], 5);

        // Initializing with the stale id starts a fresh session.
        let response = client
            .post("/mcp")
            .add_header(SESSION_HEADER, "gone")
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}))
            .await;
        response.assert_status_ok();
        let sid = response.header(SESSION_HEADER);
        assert_ne!(sid, "gone");
        assert!(state.sessions().exists(sid.to_str().unwrap()).await);
        client
            .post("/mcp")
            .add_header(SESSION_HEADER, sid)
            .json(&list)
            .await
            .assert_status_ok();
        // Clients that never send a session id keep working.
        client.post("/mcp").json(&list).await.assert_status_ok();
    }

    fn stateless_message(method: &str, extra: Value) -> Value {
        let mut params = json!({"_meta": {
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {}
        }});
        for (key, value) in extra.as_object().unwrap() {
            params[key] = value.clone();
        }
        json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
    }

    #[tokio::test]
    async fn stateless_requests_over_http() {
        let (client, state) = server();
        let post = |method: &'static str, extra: Value| {
            client
                .post("/mcp")
                .add_header("mcp-protocol-version", "2026-07-28")
                .add_header("mcp-method", method)
                .json(&stateless_message(method, extra))
        };
        // A stray session header is ignored, not looked up or echoed.
        let response = post("tools/list", json!({}))
            .add_header(SESSION_HEADER, "stray")
            .await;
        response.assert_status_ok();
        assert!(response.maybe_header(SESSION_HEADER).is_none());
        assert_eq!(response.json::<Value>()["result"]["resultType"], "complete");
        assert_eq!(state.sessions().count().await, 0);

        let response = post("ping", json!({})).await;
        response.assert_status(StatusCode::NOT_FOUND);
        assert_eq!(response.json::<Value>()["error"]["code"], -32601);

        // Mcp-Name is missing.
        let response = post("tools/call", json!({"name": "test_tool"})).await;
        response.assert_status(StatusCode::BAD_REQUEST);
        assert_eq!(response.json::<Value>()["error"]["code"], -32020);
        post("tools/call", json!({"name": "test_tool"}))
            .add_header("mcp-name", "test_tool")
            .await
            .assert_status_ok();
    }

    #[tokio::test]
    async fn unsupported_protocol_version_is_400() {
        let (client, _) = server();
        let response = client
            .post("/mcp")
            .add_header("mcp-protocol-version", "1999-01-01")
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .await;
        response.assert_status(StatusCode::BAD_REQUEST);
        assert_eq!(response.json::<Value>()["error"]["code"], -32022);
    }

    fn sse_messages(body: &str) -> Vec<Value> {
        body.lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .map(|data| serde_json::from_str(data).unwrap())
            .collect()
    }

    #[tokio::test]
    async fn progress_is_streamed_before_the_response() {
        let (client, _) = server();
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "test_tool", "arguments": {"sleep_ms": 1}, "_meta": {"progressToken": "t"}}});
        let response = client
            .post("/mcp")
            .add_header("accept", "application/json, text/event-stream")
            .json(&call)
            .await;
        response.assert_status_ok();
        assert_eq!(response.header("content-type"), "text/event-stream");
        let messages = sse_messages(&response.text());
        assert_eq!(messages.len(), 3, "{messages:?}");
        assert_eq!(messages[0]["method"], "notifications/progress");
        assert_eq!(messages[1]["params"]["progress"], 2.0);
        assert_eq!(messages[2]["id"], 1);
        assert_eq!(messages[2]["result"]["content"][0]["text"], "test result");

        // A client that does not accept a stream still gets plain JSON.
        let response = client.post("/mcp").json(&call).await;
        assert_eq!(response.json::<Value>()["id"], 1);
    }

    /// Serve on a real socket, for behaviour tied to the connection.
    async fn serve_tcp(cancelled: Arc<AtomicUsize>) -> (String, Arc<HttpState>) {
        let mut tools = ToolRegistry::new();
        tools.register(TestTool(cancelled));
        let state = Arc::new(HttpState::new("s".into(), "1".into(), tools));
        let app = HttpTransport::router_with(Arc::clone(&state), HttpOptions::default());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (url, state)
    }

    #[tokio::test]
    async fn disconnecting_cancels_the_request() {
        for accept in ["application/json", "application/json, text/event-stream"] {
            let cancelled = Arc::new(AtomicUsize::new(0));
            let (url, _) = serve_tcp(Arc::clone(&cancelled)).await;
            let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                "name": "test_tool", "arguments": {"sleep_ms": 60_000}, "_meta": {"progressToken": 1}}});
            let request = reqwest::Client::new()
                .post(url)
                .header("accept", accept)
                .timeout(Duration::from_millis(300))
                .json(&call)
                .send()
                .await;
            // The stream's headers arrive at once; the JSON response never does.
            if let Ok(response) = request {
                assert!(response.bytes().await.is_err());
            }
            let dropped = async {
                while cancelled.load(Ordering::SeqCst) == 0 {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            };
            tokio::time::timeout(Duration::from_secs(5), dropped)
                .await
                .unwrap_or_else(|_| panic!("tool kept running ({accept})"));
        }
    }

    #[tokio::test]
    async fn subscription_stream_stays_open_until_shutdown() {
        let (url, state) = serve_tcp(Arc::default()).await;
        let listen = stateless_message("subscriptions/listen", json!({"notifications": {}}));
        let post = |accept: &'static str| {
            reqwest::Client::new()
                .post(&url)
                .header("accept", accept)
                .header("mcp-protocol-version", "2026-07-28")
                .header("mcp-method", "subscriptions/listen")
                .json(&listen)
                .send()
        };
        assert_eq!(post("application/json").await.unwrap().status(), 406);

        let mut response = post("text/event-stream").await.unwrap();
        let ack = String::from_utf8(response.chunk().await.unwrap().unwrap().to_vec()).unwrap();
        assert_eq!(
            sse_messages(&ack)[0]["method"],
            "notifications/subscriptions/acknowledged"
        );
        let more = tokio::time::timeout(Duration::from_millis(100), response.chunk()).await;
        assert!(more.is_err(), "stream must stay open");
        state.handler.shutdown();
        let rest = tokio::time::timeout(Duration::from_secs(5), response.text())
            .await
            .expect("shutdown must end the stream")
            .unwrap();
        assert_eq!(sse_messages(&rest)[0]["result"]["resultType"], "complete");
    }

    #[tokio::test]
    async fn notifications_get_202_without_body() {
        let (client, _) = server();
        for body in [
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!([{"jsonrpc": "2.0", "method": "notifications/initialized"}]),
        ] {
            let response = client.post("/mcp").json(&body).await;
            response.assert_status(StatusCode::ACCEPTED);
            assert!(response.as_bytes().is_empty());
        }
    }

    #[tokio::test]
    async fn invalid_json_is_400_parse_error() {
        let (client, _) = server();
        let response = client
            .post("/mcp")
            .content_type("application/json")
            .bytes(Bytes::from_static(b"{oops"))
            .await;
        response.assert_status(StatusCode::BAD_REQUEST);
        let body: Value = response.json();
        assert_eq!(body["error"]["code"], -32700);
        assert!(body["id"].is_null());
    }

    #[tokio::test]
    async fn batch_and_tool_call_over_http() {
        let (client, _) = server();
        let response = client
            .post("/messages")
            .json(&json!([
                {"jsonrpc": "2.0", "id": 1, "method": "tools/list"},
                {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                    "params": {"name": "test_tool", "arguments": {}}}
            ]))
            .await;
        response.assert_status_ok();
        let body: Value = response.json();
        let arr = body.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[1]["result"]["content"][0]["text"], "test result");
    }

    #[tokio::test]
    async fn get_mcp_is_405() {
        let (client, _) = server();
        client
            .get("/mcp")
            .add_header("accept", "text/event-stream")
            .await
            .assert_status(StatusCode::METHOD_NOT_ALLOWED);
        client
            .get("/messages")
            .add_header("accept", "text/event-stream")
            .await
            .assert_status(StatusCode::METHOD_NOT_ALLOWED);
        client.get("/messages").await.assert_status_ok();
    }

    #[tokio::test]
    async fn simple_execute_api_catches_panics_and_missing_tools() {
        let (client, _) = server();
        let response = client
            .post("/mcp/execute")
            .json(&json!({"tool": "test_tool", "arguments": {"panic": true}}))
            .await;
        response.assert_status_ok();
        let body: Value = response.json();
        assert_eq!(body["success"], false);
        assert!(
            body["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("http boom")
        );

        let response = client
            .post("/mcp/execute")
            .json(&json!({"tool": "missing", "parameters": {}}))
            .await;
        response.assert_status(StatusCode::NOT_FOUND);
    }
}
