//! Access control and limits shared by the HTTP and REST routers.
//!
//! The MCP specification requires servers to validate the `Origin` header on
//! every request (otherwise any web page the user visits can reach a server on
//! their machine, directly or through DNS rebinding), and recommends
//! authentication. [`HttpOptions`] implements both, plus the request body
//! limit. The defaults come from the environment, so an operator can configure
//! every server without per-server code:
//!
//! | Variable | Meaning |
//! |----------|---------|
//! | `MCP_ALLOWED_ORIGINS` | Comma-separated browser origins to accept besides loopback; `*` accepts any |
//! | `MCP_AUTH_TOKEN` | Require `Authorization: Bearer <token>` on everything except `/health` |
//! | `MCP_MAX_BODY_BYTES` | Largest accepted request body (default 256 MiB) |

use std::net::IpAddr;
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderName, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use serde_json::json;
use tower_http::cors::{AllowHeaders, AllowOrigin, Any, CorsLayer};
use tracing::warn;

use crate::error::JsonRpcErrorCode;
use crate::jsonrpc::JSONRPC_VERSION;

/// Default for [`HttpOptions::max_body_bytes`]. Tool arguments carry base64
/// images, audio and model files, so axum's own 2 MB default is far too small.
pub const DEFAULT_MAX_BODY_BYTES: usize = 256 * 1024 * 1024;

/// Access control and limits for the HTTP modes; see the [module docs](self).
#[derive(Clone, PartialEq, Eq)]
pub struct HttpOptions {
    allowed_origins: Vec<String>,
    auth_token: Option<String>,
    max_body_bytes: usize,
}

impl std::fmt::Debug for HttpOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpOptions")
            .field("allowed_origins", &self.allowed_origins)
            .field(
                "auth_token",
                &self.auth_token.as_ref().map(|_| "<redacted>"),
            )
            .field("max_body_bytes", &self.max_body_bytes)
            .finish()
    }
}

impl Default for HttpOptions {
    /// Loopback origins only, no authentication, [`DEFAULT_MAX_BODY_BYTES`].
    fn default() -> Self {
        Self {
            allowed_origins: Vec::new(),
            auth_token: None,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
        }
    }
}

impl HttpOptions {
    /// Options from the `MCP_*` environment variables (see the
    /// [module docs](self)), falling back to [`HttpOptions::default`].
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let mut options = Self::default();
        for origin in lookup("MCP_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .filter(|o| !o.trim().is_empty())
        {
            options = options.allow_origin(origin);
        }
        if let Some(token) = lookup("MCP_AUTH_TOKEN") {
            options = options.auth_token(token);
        }
        if let Some(raw) = lookup("MCP_MAX_BODY_BYTES").filter(|v| !v.trim().is_empty()) {
            match raw.trim().parse() {
                Ok(bytes) => options.max_body_bytes = bytes,
                Err(_) => warn!("Ignoring MCP_MAX_BODY_BYTES: not a byte count: {raw}"),
            }
        }
        options
    }

    /// Also accept browser requests from `origin` (e.g.
    /// `https://dash.example.com`); `*` accepts every origin.
    pub fn allow_origin(mut self, origin: impl AsRef<str>) -> Self {
        let origin = origin.as_ref().trim().trim_end_matches('/');
        self.allowed_origins.push(origin.to_ascii_lowercase());
        self
    }

    /// Require `Authorization: Bearer <token>` on everything except
    /// `/health`. A blank token means no authentication.
    pub fn auth_token(mut self, token: impl AsRef<str>) -> Self {
        let token = token.as_ref().trim();
        self.auth_token = (!token.is_empty()).then(|| token.to_string());
        self
    }

    /// Reject request bodies larger than `bytes` with `413`.
    pub fn max_body_bytes(mut self, bytes: usize) -> Self {
        self.max_body_bytes = bytes;
        self
    }

    /// Whether requests must carry a bearer token.
    pub fn requires_auth(&self) -> bool {
        self.auth_token.is_some()
    }

    /// Whether a request with this `Origin` header value may proceed.
    pub fn is_origin_allowed(&self, origin: &str) -> bool {
        let origin = origin.trim().to_ascii_lowercase();
        self.allowed_origins
            .iter()
            .any(|allowed| allowed == "*" || *allowed == origin)
            || is_loopback_origin(&origin)
    }

    fn is_authorized(&self, request: &Request) -> bool {
        let Some(expected) = &self.auth_token else {
            return true;
        };
        request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split_once(' '))
            .is_some_and(|(scheme, token)| {
                scheme.eq_ignore_ascii_case("bearer")
                    && constant_time_eq(token.trim().as_bytes(), expected.as_bytes())
            })
    }

    /// Wrap `router` with the body limit, authentication, CORS and `Origin`
    /// validation. Servers that run their own axum router can use this too.
    pub fn apply(self, router: Router) -> Router {
        let options = Arc::new(self);
        let cors_options = Arc::clone(&options);
        let cors = CorsLayer::new()
            .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
                origin
                    .to_str()
                    .is_ok_and(|origin| cors_options.is_origin_allowed(origin))
            }))
            .allow_methods(Any)
            // Not `Any`: the `*` wildcard does not cover `Authorization`.
            .allow_headers(AllowHeaders::mirror_request())
            // Browser clients must be able to read the session id.
            .expose_headers([HeaderName::from_static("mcp-session-id")]);

        // The last layer added runs first: Origin, then CORS (which answers
        // preflight requests itself, before authentication), then auth.
        router
            .layer(DefaultBodyLimit::max(options.max_body_bytes))
            .layer(middleware::from_fn_with_state(
                Arc::clone(&options),
                check_auth,
            ))
            .layer(cors)
            .layer(middleware::from_fn_with_state(options, check_origin))
    }
}

fn is_loopback_origin(origin: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(origin) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|host| {
            host == "localhost"
                || host
                    .trim_matches(['[', ']'])
                    .parse::<IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        })
}

/// Compare without stopping at the first difference, so response timing does
/// not reveal how much of the token matched.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn refuse(status: StatusCode, message: &str) -> Response {
    let body = json!({
        "jsonrpc": JSONRPC_VERSION,
        "error": {"code": JsonRpcErrorCode::InvalidRequest.code(), "message": message}
    });
    (status, Json(body)).into_response()
}

async fn check_origin(
    State(options): State<Arc<HttpOptions>>,
    request: Request,
    next: Next,
) -> Response {
    for origin in request.headers().get_all(header::ORIGIN) {
        if !origin.to_str().is_ok_and(|o| options.is_origin_allowed(o)) {
            warn!("Rejected request from origin {:?}", origin);
            return refuse(
                StatusCode::FORBIDDEN,
                "Origin not allowed (see MCP_ALLOWED_ORIGINS)",
            );
        }
    }
    next.run(request).await
}

async fn check_auth(
    State(options): State<Arc<HttpOptions>>,
    request: Request,
    next: Next,
) -> Response {
    if request.uri().path() == "/health" || options.is_authorized(&request) {
        return next.run(request).await;
    }
    let mut response = refuse(StatusCode::UNAUTHORIZED, "Missing or invalid bearer token");
    response
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Bytes, http::Method, routing};

    fn server(options: HttpOptions) -> axum_test::TestServer {
        let router = Router::new()
            .route("/health", routing::get(|| async { "ok" }))
            .route(
                "/run",
                routing::post(|body: Bytes| async move { body.len().to_string() }),
            );
        axum_test::TestServer::new(options.apply(router))
    }

    #[test]
    fn loopback_origins_are_allowed_and_lookalikes_are_not() {
        let options = HttpOptions::default();
        for ok in [
            "http://localhost",
            "http://localhost:6274",
            "https://LOCALHOST:1",
            "http://127.0.0.1:8080",
            "http://[::1]:3000",
        ] {
            assert!(options.is_origin_allowed(ok), "{ok}");
        }
        for bad in [
            "https://evil.example",
            "http://localhost.evil.example",
            "http://127.0.0.1.evil.example",
            "http://192.168.0.5:8000",
            "file://localhost",
            "null",
            "",
        ] {
            assert!(!options.is_origin_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn environment_lookup() {
        let options = HttpOptions::from_lookup(|key| {
            Some(
                match key {
                    "MCP_ALLOWED_ORIGINS" => " https://Dash.example.com/ ,, http://b.test:81",
                    "MCP_AUTH_TOKEN" => " s3cret ",
                    _ => "1024",
                }
                .to_string(),
            )
        });
        assert!(options.is_origin_allowed("https://dash.example.com"));
        assert!(options.is_origin_allowed("http://b.test:81"));
        assert!(!options.is_origin_allowed("http://b.test"));
        assert!(options.requires_auth());
        assert_eq!(options.max_body_bytes, 1024);
        assert!(!format!("{options:?}").contains("s3cret"));

        // Unset or blank variables leave the defaults alone.
        assert_eq!(HttpOptions::from_lookup(|_| None), HttpOptions::default());
        assert_eq!(
            HttpOptions::from_lookup(|_| Some(" ".into())),
            HttpOptions::default()
        );
        assert!(
            HttpOptions::default()
                .allow_origin("*")
                .is_origin_allowed("https://any.example")
        );
    }

    #[tokio::test]
    async fn foreign_origins_get_403_and_no_cors_headers() {
        let client = server(HttpOptions::default());
        let response = client
            .post("/run")
            .add_header("origin", "https://evil.example")
            .await;
        response.assert_status(StatusCode::FORBIDDEN);
        assert!(
            response
                .maybe_header("access-control-allow-origin")
                .is_none()
        );

        let response = client
            .post("/run")
            .add_header("origin", "http://localhost:6274")
            .await;
        response.assert_status_ok();
        assert_eq!(
            response.header("access-control-allow-origin"),
            "http://localhost:6274"
        );
        // Non-browser clients send no Origin.
        client.post("/run").await.assert_status_ok();
    }

    #[tokio::test]
    async fn bearer_token_is_enforced_except_on_health() {
        let client = server(HttpOptions::default().auth_token("s3cret"));
        client.get("/health").await.assert_status_ok();
        let response = client.post("/run").await;
        response.assert_status(StatusCode::UNAUTHORIZED);
        assert_eq!(response.header("www-authenticate"), "Bearer");
        for bad in ["Bearer nope", "Basic s3cret", "s3cret", "Bearer s3cret2"] {
            client
                .post("/run")
                .add_header("authorization", bad)
                .await
                .assert_status(StatusCode::UNAUTHORIZED);
        }
        client
            .post("/run")
            .add_header("authorization", "bearer s3cret")
            .await
            .assert_status_ok();
        // A CORS preflight cannot carry credentials.
        let preflight = client
            .method(Method::OPTIONS, "/run")
            .add_header("origin", "http://localhost:1")
            .add_header("access-control-request-method", "POST")
            .add_header("access-control-request-headers", "authorization")
            .await;
        preflight.assert_status_ok();
        assert_eq!(
            preflight.header("access-control-allow-headers"),
            "authorization"
        );
    }

    #[tokio::test]
    async fn body_limit_is_raised_and_configurable() {
        let big = Bytes::from(vec![b'x'; 3 * 1024 * 1024]);
        let response = server(HttpOptions::default())
            .post("/run")
            .bytes(big.clone())
            .await;
        response.assert_status_ok();
        server(HttpOptions::default().max_body_bytes(1024))
            .post("/run")
            .bytes(big)
            .await
            .assert_status(StatusCode::PAYLOAD_TOO_LARGE);
    }
}
