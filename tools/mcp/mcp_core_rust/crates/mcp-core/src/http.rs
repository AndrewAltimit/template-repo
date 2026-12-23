//! Shared HTTP client construction for MCP servers.
//!
//! Most servers that talk to an upstream HTTP service hand-roll the same
//! `reqwest::Client::builder().timeout(..).build().expect(..)` block, each with
//! a different total timeout and none with a connect timeout. This module
//! centralizes that so every client gets a consistent connect timeout and the
//! build failure is surfaced as an error rather than a bespoke `expect` string.
//!
//! ```no_run
//! use std::time::Duration;
//! use mcp_core::http;
//!
//! // Fallible: propagate the (rare) builder error.
//! let client = http::build_client(Duration::from_secs(30))?;
//!
//! // Infallible: still usable for `http://` URLs on a system without CA
//! // certificates, where the builder fails.
//! let client = http::build_client_or_default(Duration::from_secs(30));
//! # Ok::<(), reqwest::Error>(())
//! ```

use std::time::Duration;

/// Default connection-establishment timeout applied to all clients built here.
///
/// Bounds the time spent opening a TCP/TLS connection so a dead or unreachable
/// host fails fast instead of waiting for the (longer) total request timeout.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Build a [`reqwest::Client`] with a total request `timeout` and the shared
/// [`DEFAULT_CONNECT_TIMEOUT`].
///
/// Returns the builder error instead of panicking; callers that construct
/// infallibly (e.g. a `new() -> Self`) can use [`build_client_or_default`].
pub fn build_client(timeout: Duration) -> reqwest::Result<reqwest::Client> {
    builder(timeout).build()
}

fn builder(timeout: Duration) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
}

/// Like [`build_client`], but when the builder fails because the system has no
/// CA certificates (slim container images), returns a client that trusts none:
/// `http://` URLs work, `https://` requests fail verification. The timeouts
/// apply either way.
///
/// (`reqwest::Client::new()` is no fallback: it panics in the same situation.)
pub fn build_client_or_default(timeout: Duration) -> reqwest::Client {
    build_client(timeout).unwrap_or_else(|e| {
        tracing::warn!("{e:?}; https:// requests will fail");
        without_roots(timeout)
    })
}

fn without_roots(timeout: Duration) -> reqwest::Client {
    builder(timeout)
        .tls_certs_only([])
        .build()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_client_succeeds_with_typical_timeout() {
        assert!(build_client(Duration::from_secs(30)).is_ok());
    }

    #[tokio::test]
    async fn fallback_client_speaks_http_and_keeps_the_timeout() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        // Accepts connections (backlog) but never answers.
        let err = without_roots(Duration::from_millis(100))
            .get(url)
            .send()
            .await
            .unwrap_err();
        assert!(err.is_timeout(), "{err:?}");
    }

    #[test]
    fn build_client_or_default_always_returns_client() {
        // Should not panic for any reasonable timeout, including zero.
        let _ = build_client_or_default(Duration::from_secs(0));
        let _ = build_client_or_default(Duration::from_secs(300));
    }
}
