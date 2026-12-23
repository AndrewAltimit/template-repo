# MCP Core Rust

> A Rust library for building MCP (Model Context Protocol) servers with support for multiple operational modes.

## Overview

This workspace provides the shared infrastructure for every Rust MCP server in
`tools/mcp/mcp_*`. A server defines tools; the library handles the protocol
(JSON-RPC 2.0, MCP lifecycle and version negotiation), the transports, and the
failure modes (panics, timeouts, malformed input).

| Mode | Description |
|------|-------------|
| **stdio** | Newline-delimited JSON-RPC over stdin/stdout (how `.mcp.json` launches servers) |
| **standalone** | MCP over HTTP (Streamable HTTP) plus a simple REST API (default) |
| **server** | REST API only - no MCP protocol |
| **client** | MCP proxy that forwards tool calls to a REST backend |

Protocol support, for the `tools` capability only:

- `2026-07-28` (current, stateless): each request declares its version in
  `params._meta`; `server/discover` and `subscriptions/listen` are implemented.
- `2025-11-25`, `2025-06-18`, `2025-03-26` and `2024-11-05` (`initialize`
  handshake): the requested revision is echoed if supported, otherwise
  `2025-11-25` is offered. The 2024-11-05 HTTP+SSE transport is not provided.

Both kinds of client are served at the same time without configuration. See
[Conformance](#conformance) for how this is checked.

## Crates

| Crate | Description |
|-------|-------------|
| `mcp-core` | `Tool` trait, registry, protocol handler, STDIO/HTTP/REST transports, typed-args and schema helpers |
| `mcp-macros` | `#[mcp_tool]` procedural macro for typed tool definitions |
| `mcp-client` | REST client used by client (proxy) mode |
| `mcp-testing` | `TestServer`, `MockTool` and assertion helpers |
| `paste-shim` | Stand-in for the unmaintained `paste` crate, patched in by servers that depend on `fastembed` |
| `mcp-ai-consult` | Shared 4-tool framework for the AI consultation servers (implement `AiIntegration::start_consult`/`finish_consult` so a long consultation does not hold the integration lock) |

## Quick Start

### Define a Tool

```rust
use async_trait::async_trait;
use mcp_core::args::ArgsExt;
use mcp_core::prelude::*;
use serde_json::{json, Value};

struct EchoTool;

#[async_trait]
impl Tool for EchoTool {
    fn name(&self) -> &str { "echo" }

    fn description(&self) -> &str {
        "Echo the input message"
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "message": {"type": "string"}
            },
            "required": ["message"]
        })
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        // Missing or non-string `message` -> InvalidParameters, never a panic.
        let msg = args.required_str("message")?;
        Ok(ToolResult::text(format!("Echo: {msg}")))
    }
}
```

An `Err` returned from `execute` is sent to the client as a tool error result
(`isError: true` with the error text), so the model can read it and retry.

### Typed arguments and derived schemas

Indexing the raw `Value` (`args["limit"].as_u64().unwrap()`) panics or silently
defaults on bad input. Two helpers avoid that:

```rust
use mcp_core::args::{ArgsExt, parse_args};
use mcp_core::schema::schema_for;
use mcp_core::schemars::{self, JsonSchema};
use serde::Deserialize;

// Per-key accessors: required_* / optional_* for str, i64, u64, f64, bool,
// plus required::<T>() / optional::<T>() for anything Deserialize.
let limit = args.optional_u64("limit")?.unwrap_or(10);

// Whole-struct: one type drives both parsing and the advertised schema.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "mcp_core::schemars")] // only needed without a direct schemars dep
struct SearchArgs {
    /// Free-text query
    query: String,
    /// Maximum number of results
    limit: Option<u32>,
}

fn schema(&self) -> Value { schema_for::<SearchArgs>() }

async fn execute(&self, args: Value) -> Result<ToolResult> {
    let args: SearchArgs = parse_args(args)?;
    // ...
}
```

### Define a Tool with `#[mcp_tool]`

The macro generates the `Tool` impl from a typed function: parameters are
deserialized into their declared Rust types, the JSON schema is derived, and a
missing/mismatched argument becomes a clean `InvalidParameters` error.

```rust
use mcp_macros::mcp_tool;

#[mcp_tool(description = "Echo the input message a number of times")]
async fn echo(
    #[mcp(description = "Message to echo")]
    message: String,
    #[mcp(description = "Repeat count", default = 1)]
    count: i64,
    #[mcp(description = "Optional suffix")]
    suffix: Option<String>,
) -> Result<String, anyhow::Error> {
    let mut out = message.repeat(count as usize);
    if let Some(s) = suffix {
        out.push_str(&s);
    }
    Ok(out)
}
// Generates a unit struct `EchoTool` implementing `Tool`; register it with
// `.tool(EchoTool)` exactly like a hand-written tool.
```

Rules the macro applies:

- A plain parameter (e.g. `message: String`) is **required**.
- `Option<T>` is **optional** (an absent key or `null` deserializes as `None`).
- `#[mcp(default = ...)]` makes a parameter optional, supplies the default (also
  for `Option<T>`: `Some(default)`), and advertises it in the schema. The
  literal keeps its JSON type (`default = 1` is an integer, `default = "x"` a
  string, `default = -1` a negative integer).
- `#[mcp(state)]` injects a parameter from the tool's own fields instead of the
  JSON arguments (see below).
- `description` may be omitted when the function has a `///` doc comment.
  `name = "..."` overrides the tool name (`[A-Za-z0-9_.-]`, max 128 chars).
- Raw identifiers map to plain keys: `r#type: String` is the `"type"` argument.
- Unknown `#[mcp_tool]`/`#[mcp]` keys, `self` receivers, destructuring patterns,
  generics and a missing return type are compile errors.
- The function returns `Result<T, E>` with `E: Display`. `T = String` becomes
  plain text, `T = ToolResult` is returned as-is (images, several blocks),
  `T = ()` becomes `OK`, and any other `T: Serialize` becomes pretty JSON.
  `Err(e)` becomes an `isError` result carrying `e.to_string()`.
- Schema types: strings, integers (`minimum: 0` for unsigned), numbers,
  booleans, arrays with `items`, maps as objects. Other types (your own structs
  and enums, `serde_json::Value`) are left unconstrained in the schema and
  validated by serde at call time.

The generated code only references `mcp_core`, so the server crate needs no
direct `serde_json`/`async-trait` dependency for it.

#### Stateful tools with `#[mcp(state)]`

Most real tools need shared state (a store, an HTTP client, a job registry).
Mark those parameters `#[mcp(state)]`: they are excluded from the input schema
and instead become struct fields populated by a generated `new(...)`
constructor (state parameters, in declaration order). State types must be
`Clone` (typically an `Arc<...>`).

```rust
#[mcp_tool(description = "Add an amount to a shared counter")]
async fn add(
    #[mcp(state)]
    counter: std::sync::Arc<std::sync::atomic::AtomicI64>,
    #[mcp(description = "Amount to add")]
    amount: i64,
) -> Result<i64, anyhow::Error> {
    use std::sync::atomic::Ordering;
    Ok(counter.fetch_add(amount, Ordering::SeqCst) + amount)
}
// Generates `AddTool { counter: ... }` with `AddTool::new(counter)`.
// Register with: `.tool(AddTool::new(counter.clone()))`
```

See `crates/mcp-core/tests/mcp_tool_macro.rs` for the executable reference.

### Results: text, JSON, images, resources

```rust
ToolResult::text("done");
ToolResult::json(&my_serializable)?;           // pretty-printed JSON text
ToolResult::error("file not found");           // isError: true
ToolResult::json_error(&json!({"status": "error", "code": 7}))?;
ToolResult::with_content(vec![
    Content::text("rendered"),
    Content::image_bytes(&png_bytes, "image/png"), // base64-encodes for you
    Content::resource("file:///out/render.png", "image/png"), // sent as resource_link
]);
```

Tools can also advertise a display `title()` and `annotations()` (read-only,
destructive, idempotent, open-world hints) by overriding the default trait
methods, e.g. `fn annotations(&self) -> Option<ToolAnnotations> { Some(ToolAnnotations::read_only()) }`.

### Progress notifications

Inside `execute`, report progress for long operations. It is a no-op unless
the client sent a progress token (over HTTP it must also accept
`text/event-stream`; the call is then answered with an event stream):

```rust
for (i, frame) in frames.iter().enumerate() {
    mcp_core::context::report_progress(i as f64, Some(frames.len() as f64), Some("rendering"));
    render(frame).await?;
}
```

The context is task-local: capture `mcp_core::context::current()` before moving
work onto a `tokio::spawn`ed task. Once the request has been answered or
cancelled, further notifications for it are dropped.

### Create a Server

```rust
use clap::Parser;
use mcp_core::{MCPServer, init_logging, server::MCPServerArgs};
use std::time::Duration;

#[derive(Parser)]
struct Args {
    #[command(flatten)]
    server: MCPServerArgs, // --mode, --host, --port, --backend-url, --log-level
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    init_logging(&args.server.log_level); // stderr only; RUST_LOG overrides

    let server = args
        .server
        .apply_to(MCPServer::builder("my-server", "1.0.0"))
        .tool(EchoTool)
        .instructions("Use `echo` to test connectivity.") // optional
        .tool_timeout(Duration::from_secs(300))           // optional
        .build();

    server.run().await?;
    Ok(())
}
```

`tool_timeout` applies in every mode. Other builder options: `.host(IpAddr)`
(HTTP bind address, default `0.0.0.0`), `.http_options(HttpOptions)` (see
[HTTP access control](#http-access-control)), `.tools_boxed(iter)` (register a `Vec<BoxedTool>`, e.g. from
`mcp_ai_consult::make_tools`), and `.into_handler()` on the built server to get
the protocol handler without a transport. HTTP modes shut down gracefully on
Ctrl-C/SIGTERM; `mcp_core::server::shutdown_signal()` is public for servers
that run their own axum routers.

### Run the Example

```bash
# Build and run the example server
cargo run --example echo_server -- --port 8080

# Test the endpoints
curl http://localhost:8080/health
curl http://localhost:8080/mcp/tools
curl -X POST http://localhost:8080/mcp/execute \
  -H 'Content-Type: application/json' \
  -d '{"tool": "echo", "arguments": {"message": "hello"}}'

# JSON-RPC over STDIO
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' \
  | cargo run -q --example echo_server -- --mode stdio
```

## Protocol behaviour

| Situation | Response |
|-----------|----------|
| Unparseable JSON | `-32700` Parse error (`id: null`); STDIO keeps reading |
| Not a request object, bad `jsonrpc`/`id`/`params`, empty batch | `-32600` Invalid Request |
| Unknown method | `-32601` Method not found |
| Bad `tools/call` params, unknown tool name | `-32602` Invalid params |
| Tool returns `Err`, panics, or exceeds `tool_timeout` | Result with `isError: true` |
| Panic outside `execute` (e.g. in `schema()`) | `-32603` Internal error |
| Unknown protocol version | `-32022`, listing the supported versions (HTTP: `400`) |
| Notification / client response | No response (HTTP: `202 Accepted`) |
| Batch (array) | Array of responses; members processed concurrently (`-32600` for `2026-07-28` requests) |
| `ping` | `{}` (handshake revisions only) |
| `resources/list`, `prompts/list` | Empty lists for handshake clients (capabilities not advertised) |

STDIO specifics: requests run concurrently (a slow tool does not block `ping`),
`notifications/cancelled` aborts the matching request and suppresses its
response, `\r\n` and blank lines are tolerated, invalid UTF-8 is a parse error,
and on EOF in-flight requests get up to 30 s to finish so their responses are
still written. SIGTERM or Ctrl-C cancels in-flight requests and exits at once
(needed as PID 1 in a container, where SIGTERM is otherwise ignored). Set
`kill_on_drop(true)` on child processes so a cancelled tool does not leave them
running. Never write to stdout from a tool (`println!` corrupts the
protocol stream); logging goes to stderr.

HTTP specifics: closing the connection cancels the request
(`notifications/cancelled` is accepted but has no effect). A request with an
unknown or terminated `Mcp-Session-Id` gets `404`, so the client initializes
again; the header is otherwise optional. `2026-07-28` requests must repeat the
version, method and tool name in the `MCP-Protocol-Version`, `Mcp-Method` and
`Mcp-Name` headers (`400` and `-32020` on mismatch), unknown methods get `404`,
and there are no sessions. Tool schemas may mark properties with `x-mcp-header`;
the matching `Mcp-Param-*` headers are then validated.

## HTTP Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/mcp`, `/messages`, `/mcp/rpc` | POST | MCP JSON-RPC (Streamable HTTP); `initialize` issues `Mcp-Session-Id` |
| `/mcp`, `/messages` | DELETE | Terminate the session in `Mcp-Session-Id` |
| `/mcp` | GET | `405` (no server-initiated SSE stream) |
| `/health` | GET | Health check |
| `/mcp/tools` | GET | List available tools (simple API) |
| `/mcp/execute` | POST | Execute a tool (simple API) |
| `/.well-known/mcp` | GET | MCP discovery |

Server (REST-only) mode instead serves `GET /health`, `GET /tools`,
`POST /tools/{name}/call` and `POST /execute`.

### HTTP access control

These apply to every HTTP mode of every server; no code is needed. To set them
in code instead, pass `HttpOptions` to the builder.

| Variable | Default | Effect |
|----------|---------|--------|
| `MCP_ALLOWED_ORIGINS` | loopback only | Comma-separated browser origins to accept as well (`https://dash.example.com`), or `*`. Others get `403`. Requests without an `Origin` header (curl, SDKs, Claude Code) are not affected |
| `MCP_AUTH_TOKEN` | none | Require `Authorization: Bearer <token>` on everything except `/health` |
| `MCP_BACKEND_AUTH_TOKEN` | none | Client mode: the token to send to the backend |
| `MCP_MAX_BODY_BYTES` | 268435456 (256 MiB) | Larger request bodies get `413` |

The server binds to all interfaces by default because containers need that, and
without a token anyone who can reach the port can call every tool. Pass
`--host 127.0.0.1` when running outside a container.

## CLI Arguments

All servers that flatten `MCPServerArgs` support:

```
--mode <MODE>         standalone, server, client, stdio [default: standalone]
--host <HOST>         HTTP bind address [default: 0.0.0.0]
--port <PORT>         Port to listen on [default: 8000]
--backend-url <URL>   Backend URL (required for client mode)
--log-level <LEVEL>   Log level [default: info]; RUST_LOG takes precedence
```

## Testing

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The `mcp-testing` crate provides a `TestServer` that registers real tools and
calls them over the actual `Tool::execute` JSON boundary (with the production
panic boundary), or through the full protocol handler:

```rust
use mcp_testing::{TestServer, assertions};
use serde_json::json;

let server = TestServer::new().with_tool(MyTool { /* shared state */ });
let result = server.call_tool("my_tool", json!({ "field": "value" })).await.unwrap();
assertions::assert_success(&result);

// JSON-RPC level: error codes, isError mapping, tools/list output.
let resp = server.rpc("tools/call", json!({"name": "my_tool", "arguments": {}})).await;
assert_eq!(resp["result"]["isError"], true);
```

To check what a `MockTool` was called with, keep an `Arc<MockTool>` and register
a clone of it with `.with_tool_boxed(Arc::<MockTool>::clone(&mock))`.

See `mcp_sprite_sheet`'s `execute_path_tests` for a worked example that drives
a multi-tool workflow over a shared store.

### Conformance

`examples/conformance_server.rs` is a fixture for the official
[conformance suite](https://github.com/modelcontextprotocol/conformance):

```bash
cargo run --example conformance_server -- --port 8080
npx @modelcontextprotocol/conformance@0.2.0 server --url http://localhost:8080/mcp \
  --spec-version 2026-07-28 --scenario http-header-validation
```

With suite 0.2.0, these scenarios pass:

| Revision | Scenarios |
|----------|-----------|
| `2026-07-28` | `http-header-validation`, `http-custom-header-server-validation`, `dns-rebinding-protection`, `json-schema-2020-12`, `server-sse-multiple-streams`, `tools-list`, `tools-call-{simple-text,image,error,with-progress}` |
| `2025-11-25` | `server-initialize`, `server-session-lifecycle`, `ping`, `dns-rebinding-protection`, `json-schema-2020-12`, `server-sse-multiple-streams`, `tools-list`, `tools-call-{simple-text,image,error,with-progress}` |

Two more pass in part: `server-stateless` (25 of 28; the rest need fixture tools
that use sampling or elicitation) and `caching` (4 of 7; the rest cover prompts
and resources). Scenarios for unsupported features (prompts, resources,
elicitation, sampling, audio, tasks) do not apply.

## Project Structure

```
tools/mcp/mcp_core_rust/
├── Cargo.toml              # Workspace definition
├── README.md               # This file
└── crates/
    ├── mcp-core/           # Core library
    │   ├── src/
    │   │   ├── lib.rs      # Public API
    │   │   ├── server.rs   # MCPServer builder, modes, logging, shutdown
    │   │   ├── tool.rs     # Tool trait, results, registry, panic boundary
    │   │   ├── args.rs     # Typed argument extraction
    │   │   ├── schema.rs   # schemars-based input schemas
    │   │   ├── context.rs  # Per-request context, progress notifications
    │   │   ├── error.rs    # Error types and JSON-RPC code mapping
    │   │   ├── session.rs  # Bounded session management
    │   │   ├── stateless.rs # 2026-07-28 request metadata and header validation
    │   │   ├── jsonrpc.rs  # JSON-RPC / MCP wire types, version negotiation
    │   │   ├── http.rs     # Shared reqwest client construction
    │   │   └── transport/  # handler (protocol), stdio, http, rest, options (HTTP access control)
    │   ├── tests/          # Macro and proxy-client integration tests
    │   └── examples/       # echo_server.rs, conformance_server.rs
    ├── mcp-macros/         # #[mcp_tool] proc macro
    ├── mcp-client/         # REST client
    ├── mcp-testing/        # Test utilities
    ├── mcp-ai-consult/     # Shared AI consultation tools
    └── paste-shim/         # Replacement for the unmaintained `paste` crate
```

## Robustness: tool-execution panic boundary

Every transport runs tools through `ToolRegistry::call`, which wraps
`Tool::execute` in a `catch_unwind` boundary. If a tool panics (for example a
stray `.unwrap()` on a malformed argument) the panic is caught and returned as
an MCP tool error (`isError: true`) instead of unwinding the connection task or
crashing the server. This is a safety net, not a license to panic: prefer
`#[mcp_tool]`, `mcp_core::args`, or explicit `InvalidParameters` errors so
failures are typed rather than caught. Note that a panic while holding a
`std::sync::Mutex` poisons it; use `tokio::sync` locks or atomics for tool
state.

## Shared HTTP client

Servers that call an upstream HTTP service should build their `reqwest::Client`
via `mcp_core::http` instead of hand-rolling a builder. Both helpers apply a
shared connect timeout (`DEFAULT_CONNECT_TIMEOUT`, 10s) on top of the caller's
total request timeout, so a dead host fails fast:

```rust
use std::time::Duration;
use mcp_core::http;

// Infallible: never panics; falls back to a default client if the (rare)
// builder error occurs, so the server can still start. Use in `new() -> Self`.
let client = http::build_client_or_default(Duration::from_secs(30));

// Fallible: propagate the builder error where you have a `Result` to return.
let client = http::build_client(Duration::from_secs(30))?;
```

## Error conversions

`MCPError` converts from `serde_json::Error`, `std::io::Error` and
`anyhow::Error` (with its context chain), so `?` works on those directly inside
`execute`. Shorthands: `MCPError::invalid_params(msg)`, `MCPError::internal(msg)`
(usable as `.map_err(MCPError::internal)`), `MCPError::execution_failed(msg)`.

## Known limitations

- `ToolResult` has no `structuredContent`/`outputSchema` support yet (adding a
  field would break servers that build `ToolResult { .. }` literally), nor audio
  or embedded-resource content.
- Client (proxy) mode does not forward tool `title()` and `annotations()`,
  progress or cancellation, and passes on content types it does not know as JSON
  text.
- Authentication is a single static token, not the OAuth flow of the MCP
  authorization specification. TLS needs a reverse proxy.
- STDIO messages have no size limit (the peer is the parent process).
