//! The per-request protocol introduced by MCP revision `2026-07-28`.
//!
//! That revision has no `initialize` handshake and no sessions: every request
//! declares its protocol version and client capabilities in `params._meta`,
//! and over HTTP mirrors some of its fields into headers. This module decides
//! which revision family a request belongs to, validates it, and adds the
//! fields that revision requires on results. The handshake-based revisions
//! ([`SUPPORTED_PROTOCOL_VERSIONS`]) are served alongside it.

use axum::http::HeaderMap;
use serde_json::{Map, Value, json};

use crate::error::JsonRpcErrorCode;
use crate::jsonrpc::{
    HEADER_MISMATCH, JsonRpcError, STATELESS_PROTOCOL_VERSION, SUPPORTED_PROTOCOL_VERSIONS,
    UNSUPPORTED_PROTOCOL_VERSION, all_protocol_versions,
};
use crate::tool::ToolRegistry;

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CLIENT_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";
pub(crate) const META_SUBSCRIPTION_ID: &str = "io.modelcontextprotocol/subscriptionId";

const VERSION_HEADER: &str = "mcp-protocol-version";
const METHOD_HEADER: &str = "mcp-method";
const NAME_HEADER: &str = "mcp-name";
const PARAM_HEADER_PREFIX: &str = "mcp-param-";

/// How long clients may cache `tools/list` and `server/discover`. The tool set
/// is fixed for the life of the process; this bounds staleness after an upgrade.
const CACHE_TTL_MS: u64 = 300_000;

/// Which family of protocol revisions governs a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Era {
    /// `2025-11-25` and earlier: `initialize`, then plain requests.
    Handshake,
    /// `2026-07-28`: self-describing requests.
    Stateless,
}

fn invalid_params(message: impl Into<String>) -> JsonRpcError {
    JsonRpcError::new(JsonRpcErrorCode::InvalidParams.code(), message)
}

fn unsupported_version(requested: &str) -> JsonRpcError {
    JsonRpcError::with_data(
        UNSUPPORTED_PROTOCOL_VERSION,
        "Unsupported protocol version",
        json!({"supported": all_protocol_versions(), "requested": requested}),
    )
}

/// The version a message declares in `params._meta`, whatever its JSON type.
fn declared_version(params: &Value) -> Option<&Value> {
    params.get("_meta")?.get(META_VERSION)
}

/// Whether a raw message declares the stateless revision.
pub(crate) fn is_stateless(message: &Value) -> bool {
    message
        .get("params")
        .and_then(declared_version)
        .is_some_and(|v| v == STATELESS_PROTOCOL_VERSION)
}

/// Classify a request and validate the metadata its revision requires.
pub(crate) fn classify(method: &str, params: &Value) -> Result<Era, JsonRpcError> {
    let has_capabilities = params
        .get("_meta")
        .and_then(|m| m.get(META_CLIENT_CAPABILITIES))
        .map(Value::is_object);
    match declared_version(params) {
        // Methods or metadata that only exist in the stateless revision.
        None if has_capabilities.is_some()
            || matches!(method, "server/discover" | "subscriptions/listen") =>
        {
            Err(invalid_params(format!(
                "Missing _meta field: {META_VERSION}"
            )))
        },
        None => Ok(Era::Handshake),
        Some(Value::String(v)) if v == STATELESS_PROTOCOL_VERSION => {
            if has_capabilities == Some(true) {
                Ok(Era::Stateless)
            } else {
                Err(invalid_params(format!(
                    "Missing or invalid _meta field: {META_CLIENT_CAPABILITIES}"
                )))
            }
        },
        Some(Value::String(v)) if SUPPORTED_PROTOCOL_VERSIONS.contains(&v.as_str()) => {
            Ok(Era::Handshake)
        },
        Some(Value::String(v)) => Err(unsupported_version(v)),
        Some(_) => Err(invalid_params(format!("{META_VERSION} must be a string"))),
    }
}

/// Add the fields every `2026-07-28` result carries, plus caching hints for
/// the cacheable methods.
pub(crate) fn complete_result(method: &str, result: &mut Value, name: &str, version: &str) {
    let Some(result) = result.as_object_mut() else {
        return;
    };
    result.insert("resultType".into(), json!("complete"));
    let meta = result
        .entry("_meta")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(meta) = meta.as_object_mut() {
        meta.insert(
            META_SERVER_INFO.into(),
            json!({"name": name, "version": version}),
        );
    }
    if matches!(method, "tools/list" | "server/discover") {
        result.insert("ttlMs".into(), json!(CACHE_TTL_MS));
        result.insert("cacheScope".into(), json!("private"));
    }
}

// ============================================================================
// Streamable HTTP header validation
// ============================================================================

fn mismatch(message: impl std::fmt::Display) -> JsonRpcError {
    JsonRpcError::new(HEADER_MISMATCH, format!("Header mismatch: {message}"))
}

/// A header's value: `Ok(None)` when absent, an error when repeated or not
/// visible ASCII.
fn header<'a>(headers: &'a HeaderMap, name: &str) -> Result<Option<&'a str>, JsonRpcError> {
    let mut values = headers.get_all(name).iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(mismatch(format!("{name} is repeated")));
    }
    value
        .to_str()
        .map(|v| Some(v.trim()))
        .map_err(|_| mismatch(format!("{name} contains invalid characters")))
}

/// Undo the `=?base64?...?=` encoding used for values that are not plain ASCII.
fn decode_value(raw: &str) -> Option<String> {
    match raw
        .strip_prefix("=?base64?")
        .and_then(|v| v.strip_suffix("?="))
    {
        Some(encoded) => String::from_utf8(base64_decode(encoded)?).ok(),
        None => Some(raw.to_string()),
    }
}

/// Strict RFC 4648 (padded) decoding.
fn base64_decode(encoded: &str) -> Option<Vec<u8>> {
    let bytes = encoded.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let data = encoded.trim_end_matches('=').as_bytes();
    if bytes.len() - data.len() > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &b in data {
        let sextet = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(sextet);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

fn expect_header(headers: &HeaderMap, name: &str, expected: &str) -> Result<(), JsonRpcError> {
    let raw = header(headers, name)?.ok_or_else(|| mismatch(format!("{name} is required")))?;
    let value = decode_value(raw).ok_or_else(|| mismatch(format!("{name} is not valid base64")))?;
    if value == expected {
        Ok(())
    } else {
        Err(mismatch(format!(
            "{name} header value '{value}' does not match body value '{expected}'"
        )))
    }
}

/// Validate the `Mcp-Param-*` headers of a tool whose input schema marks
/// properties with `x-mcp-header`.
fn check_param_headers(
    headers: &HeaderMap,
    schema: &Value,
    arguments: &Value,
) -> Result<(), JsonRpcError> {
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Ok(());
    };
    for (key, property) in properties {
        let argument = arguments.get(key).unwrap_or(&Value::Null);
        if let Some(suffix) = property.get("x-mcp-header").and_then(Value::as_str) {
            let name = format!("{PARAM_HEADER_PREFIX}{}", suffix.to_ascii_lowercase());
            let expected = match argument {
                Value::String(s) => Some(s.clone()),
                Value::Bool(b) => Some(b.to_string()),
                Value::Number(n) => Some(n.to_string()),
                // Absent or null: no header is expected.
                _ => None,
            };
            match expected {
                Some(expected) => {
                    // Numbers compare numerically (`42.0` equals `42`).
                    let same_number = argument.is_number()
                        && header(headers, &name)?
                            .and_then(|raw| raw.parse::<f64>().ok())
                            .is_some_and(|v| Some(v) == argument.as_f64());
                    if !same_number {
                        expect_header(headers, &name, &expected)?;
                    }
                },
                None if headers.contains_key(&name) => {
                    return Err(mismatch(format!("{name} has no matching body value")));
                },
                None => {},
            }
        }
        check_param_headers(headers, property, argument)?;
    }
    Ok(())
}

/// Validate the protocol headers of an HTTP POST against its body, returning
/// the revision family to serve it under. Any error must be answered with
/// `400 Bad Request`.
pub(crate) fn check_http(
    headers: &HeaderMap,
    message: &Value,
    tools: &ToolRegistry,
) -> Result<Era, JsonRpcError> {
    let null = Value::Null;
    let params = message.get("params").unwrap_or(&null);
    let in_header = header(headers, VERSION_HEADER)?;
    let in_body = declared_version(params).and_then(Value::as_str);

    match (in_header, in_body) {
        (Some(h), Some(b)) if h != b => {
            return Err(mismatch(format!(
                "{VERSION_HEADER} header value '{h}' does not match body value '{b}'"
            )));
        },
        (None, Some(b)) if !SUPPORTED_PROTOCOL_VERSIONS.contains(&b) => {
            return Err(mismatch(format!("{VERSION_HEADER} is required")));
        },
        _ => {},
    }
    match in_header.or(in_body) {
        Some(STATELESS_PROTOCOL_VERSION) => {},
        Some(v) if !SUPPORTED_PROTOCOL_VERSIONS.contains(&v) => return Err(unsupported_version(v)),
        _ => return Ok(Era::Handshake),
    }

    if message.is_array() {
        return Err(JsonRpcError::new(
            JsonRpcErrorCode::InvalidRequest.code(),
            format!("Batches are not part of protocol version {STATELESS_PROTOCOL_VERSION}"),
        ));
    }
    // Only requests carry the metadata and headers; notifications do not.
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return Ok(Era::Stateless);
    };
    if message.get("id").is_none() {
        return Ok(Era::Stateless);
    }
    expect_header(headers, METHOD_HEADER, method)?;
    if classify(method, params)? == Era::Handshake {
        return Err(invalid_params(format!(
            "Missing _meta field: {META_VERSION}"
        )));
    }
    if method == "tools/call"
        && let Some(name) = params.get("name").and_then(Value::as_str)
    {
        expect_header(headers, NAME_HEADER, name)?;
        if let Some(tool) = tools.get(name) {
            let arguments = params.get("arguments").unwrap_or(&null);
            check_param_headers(headers, &tool.schema(), arguments)?;
        }
    }
    Ok(Era::Stateless)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool::{FnTool, ToolResult};

    fn meta(version: &str) -> Value {
        json!({"_meta": {META_VERSION: version, META_CLIENT_CAPABILITIES: {}}})
    }

    #[test]
    fn classification() {
        assert_eq!(classify("tools/list", &json!({})), Ok(Era::Handshake));
        assert_eq!(classify("tools/list", &Value::Null), Ok(Era::Handshake));
        assert_eq!(
            classify("tools/list", &meta(STATELESS_PROTOCOL_VERSION)),
            Ok(Era::Stateless)
        );
        assert_eq!(
            classify("tools/list", &meta("2025-11-25")),
            Ok(Era::Handshake)
        );

        let err = classify("tools/list", &meta("1900-01-01")).unwrap_err();
        assert_eq!(err.code, UNSUPPORTED_PROTOCOL_VERSION);
        let data = err.data.unwrap();
        assert_eq!(data["requested"], "1900-01-01");
        assert_eq!(data["supported"][0], STATELESS_PROTOCOL_VERSION);

        for (method, params) in [
            ("server/discover", json!({})),
            (
                "tools/list",
                json!({"_meta": {META_VERSION: STATELESS_PROTOCOL_VERSION}}),
            ),
            (
                "tools/list",
                json!({"_meta": {META_CLIENT_CAPABILITIES: {}}}),
            ),
            ("tools/list", json!({"_meta": {META_VERSION: 7}})),
        ] {
            let err = classify(method, &params).unwrap_err();
            assert_eq!(err.code, -32602, "{method} {params}");
        }
    }

    #[test]
    fn header_value_decoding() {
        assert_eq!(decode_value("plain").as_deref(), Some("plain"));
        assert_eq!(
            decode_value("=?base64?IHBhZGRlZCA=?=").as_deref(),
            Some(" padded ")
        );
        assert_eq!(
            decode_value("=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?=").as_deref(),
            Some("=?base64?literal?=")
        );
        assert_eq!(decode_value("=?base64??=").as_deref(), Some(""));
        for bad in ["=?base64?abc?=", "=?base64?a*==?=", "=?base64?a===?="] {
            assert_eq!(decode_value(bad), None, "{bad}");
        }
        for sample in ["", "f", "fo", "foo", "h\u{e9}llo"] {
            let encoded = crate::tool::base64_encode(sample.as_bytes());
            assert_eq!(base64_decode(&encoded).unwrap(), sample.as_bytes());
        }
    }

    fn check(pairs: &[(&'static str, &'static str)], message: &Value) -> Result<Era, i32> {
        let mut headers = HeaderMap::new();
        for (k, v) in pairs {
            headers.append(*k, v.parse().unwrap());
        }
        let mut tools = ToolRegistry::new();
        tools.register(FnTool::new(
            "sql",
            "",
            json!({"type": "object", "properties": {
                "region": {"type": "string", "x-mcp-header": "Region"},
                "opts": {"type": "object", "properties": {
                    "shard": {"type": "integer", "x-mcp-header": "Shard"}}}
            }}),
            |_| Box::pin(async { Ok(ToolResult::text("ok")) }),
        ));
        check_http(&headers, message, &tools).map_err(|e| e.code)
    }

    fn call(arguments: Value) -> Value {
        let mut params = meta(STATELESS_PROTOCOL_VERSION);
        params["name"] = json!("sql");
        params["arguments"] = arguments;
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params})
    }

    const V: (&str, &str) = ("mcp-protocol-version", STATELESS_PROTOCOL_VERSION);
    const M: (&str, &str) = ("mcp-method", "tools/call");
    const N: (&str, &str) = ("mcp-name", "sql");

    #[test]
    fn standard_headers_must_match_the_body() {
        let msg = call(json!({}));
        assert_eq!(check(&[V, M, N], &msg), Ok(Era::Stateless));
        assert_eq!(
            check(&[V, M, ("mcp-name", "=?base64?c3Fs?=")], &msg),
            Ok(Era::Stateless)
        );
        for headers in [
            &[M, N][..],
            &[V, N],
            &[V, M],
            &[V, M, ("mcp-name", "SQL")],
            &[V, ("mcp-method", "tools/list"), N],
            &[V, M, N, N],
            &[("mcp-protocol-version", "2025-11-25"), M, N],
        ] {
            assert_eq!(check(headers, &msg), Err(HEADER_MISMATCH), "{headers:?}");
        }
    }

    #[test]
    fn parameter_headers_must_match_the_arguments() {
        let region = ("mcp-param-region", "us-west1");
        let msg = call(json!({"region": "us-west1"}));
        assert_eq!(check(&[V, M, N, region], &msg), Ok(Era::Stateless));
        assert_eq!(check(&[V, M, N], &msg), Err(HEADER_MISMATCH));
        assert_eq!(
            check(&[V, M, N, region], &call(json!({"region": "eu"}))),
            Err(HEADER_MISMATCH)
        );
        assert_eq!(
            check(&[V, M, N, region], &call(json!({}))),
            Err(HEADER_MISMATCH)
        );
        let msg = call(json!({"opts": {"shard": 42}}));
        assert_eq!(
            check(&[V, M, N, ("mcp-param-shard", "42.0")], &msg),
            Ok(Era::Stateless)
        );
        assert_eq!(
            check(&[V, M, N, ("mcp-param-shard", "43")], &msg),
            Err(HEADER_MISMATCH)
        );
    }

    #[test]
    fn handshake_requests_only_need_a_known_version() {
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
        assert_eq!(check(&[], &msg), Ok(Era::Handshake));
        assert_eq!(
            check(&[("mcp-protocol-version", "2025-06-18")], &msg),
            Ok(Era::Handshake)
        );
        assert_eq!(
            check(&[("mcp-protocol-version", "1999-01-01")], &msg),
            Err(UNSUPPORTED_PROTOCOL_VERSION)
        );
        // The stateless version in the header needs matching metadata.
        assert_eq!(check(&[V, ("mcp-method", "tools/list")], &msg), Err(-32602));
        assert_eq!(check(&[V], &json!([msg])), Err(-32600));
        let note = json!({"jsonrpc": "2.0", "method": "notifications/x"});
        assert_eq!(check(&[V], &note), Ok(Era::Stateless));
    }
}
