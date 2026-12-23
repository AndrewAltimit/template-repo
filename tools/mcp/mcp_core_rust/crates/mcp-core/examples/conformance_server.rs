//! Fixture server for the official MCP conformance suite, exposing the tools
//! its tool scenarios look for.
//!
//! ```bash
//! cargo run --example conformance_server -- --port 8080
//! npx @modelcontextprotocol/conformance server --url http://localhost:8080/mcp \
//!     --spec-version 2026-07-28 --scenario server-stateless
//! ```
//!
//! README.md lists the scenarios that apply to a tools-only server.

use clap::Parser;
use mcp_core::context::report_progress;
use mcp_core::tool::FnTool;
use mcp_core::{init_logging, prelude::*, server::MCPServerArgs};
use serde_json::{Value, json};

/// A 1x1 PNG.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

fn fixed(name: &str, schema: Value, result: ToolResult) -> BoxedTool {
    std::sync::Arc::new(FnTool::new(
        name,
        "Conformance fixture",
        schema,
        move |_| {
            let result = result.clone();
            Box::pin(async move { Ok(result) })
        },
    ))
}

fn tools() -> Vec<BoxedTool> {
    let no_args = || json!({"type": "object", "properties": {}});
    vec![
        fixed(
            "test_simple_text",
            no_args(),
            ToolResult::text("This is a simple text response for testing."),
        ),
        fixed(
            "test_image_content",
            no_args(),
            ToolResult::with_content(vec![Content::image(PIXEL, "image/png")]),
        ),
        fixed(
            "test_error_handling",
            no_args(),
            ToolResult::error("This tool intentionally returns an error for testing"),
        ),
        fixed("test_logging_tool", no_args(), ToolResult::text("quiet")),
        fixed(
            "test_custom_headers",
            json!({
                "type": "object",
                "properties": {
                    "region": {"type": "string", "x-mcp-header": "Region"},
                    "priority": {"type": "integer", "x-mcp-header": "Priority"},
                    "verbose": {"type": "boolean", "x-mcp-header": "Verbose"},
                    "query": {"type": "string"}
                }
            }),
            ToolResult::text("ok"),
        ),
        fixed(
            "json_schema_2020_12_tool",
            json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "type": "object",
                "$defs": {"address": {"$anchor": "addressDef", "type": "object", "properties": {
                    "street": {"type": "string"}, "city": {"type": "string"}}}},
                "properties": {
                    "name": {"type": "string"},
                    "address": {"$ref": "#/$defs/address"},
                    "contactMethod": {"type": "string", "enum": ["phone", "email"]},
                    "phone": {"type": "string"},
                    "email": {"type": "string"}
                },
                "allOf": [{"anyOf": [{"required": ["phone"]}, {"required": ["email"]}]}],
                "if": {
                    "properties": {"contactMethod": {"const": "phone"}},
                    "required": ["contactMethod"]
                },
                "then": {"required": ["phone"]},
                "else": {"required": ["email"]},
                "additionalProperties": false
            }),
            ToolResult::text("ok"),
        ),
        std::sync::Arc::new(FnTool::new(
            "test_tool_with_progress",
            "Conformance fixture",
            no_args(),
            |_| {
                Box::pin(async {
                    for step in [0.0, 50.0, 100.0] {
                        report_progress(step, Some(100.0), None);
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    }
                    Ok(ToolResult::text("done"))
                })
            },
        )),
    ]
}

#[derive(Parser)]
struct Args {
    #[command(flatten)]
    server: MCPServerArgs,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    init_logging(&args.server.log_level);
    args.server
        .apply_to(MCPServer::builder("conformance-server", "1.0.0"))
        .tools_boxed(tools())
        .build()
        .run()
        .await?;
    Ok(())
}
