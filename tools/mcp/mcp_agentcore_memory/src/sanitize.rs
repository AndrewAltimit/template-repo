//! Content sanitization so that secrets never reach the memory store.
//!
//! Two layers run over every piece of text (memory content and string
//! metadata values) before it is embedded or stored:
//!
//! 1. **Known secret formats** (vendor key prefixes, `password=...` style
//!    assignments, PEM private-key blocks, connection strings with inline
//!    passwords, JWTs, ...) are replaced with `[REDACTED]`.
//! 2. **High-entropy blobs**: base64/url-safe tokens of 20+ chars whose Shannon
//!    entropy exceeds 4.5 bits/char and that contain both letters and digits
//!    are replaced with `[HIGH_ENTROPY_REDACTED]`. Requiring a digit keeps long
//!    identifiers and paths (`tools/mcp/mcp_agentcore_memory/src`) intact.
//!
//! This is a best-effort safety net, not a guarantee: callers should still
//! avoid sending credentials to memory tools.

use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

/// Replacement for a known-pattern match.
pub const REDACTED: &str = "[REDACTED]";
/// Replacement for a high-entropy token.
pub const HIGH_ENTROPY_REDACTED: &str = "[HIGH_ENTROPY_REDACTED]";

const ENTROPY_THRESHOLD: f64 = 4.5;
const ENTROPY_MIN_LEN: usize = 20;

/// Build a regex from a pattern that is a compile-time constant in this file.
///
/// Every pattern below is covered by `all_patterns_compile`; if one were ever
/// broken the pattern is skipped (with an error log) instead of panicking.
fn compile(name: &'static str, pattern: &str) -> Option<(&'static str, Regex)> {
    match Regex::new(pattern) {
        Ok(re) => Some((name, re)),
        Err(e) => {
            tracing::error!("sanitizer pattern '{name}' failed to compile: {e}");
            None
        },
    }
}

/// Names that mark a value as a secret, with an optional environment suffix
/// (`DB_PASSWORD_PROD`). Any other suffix makes it something else
/// (`max_tokens`, `token_type`, `secret_name`, `PASSWORD_FILE`).
macro_rules! secret_label {
    () => {
        r"(?:(?:api|secret|access|private|signing|encryption)[_-]?keys?|secrets?|passwd|passwords?|token|credentials?)(?:[_-]?(?:production|prod|staging|stage|development|dev|testing|test|local|live|backup|old|new|v?[0-9]+))?"
    };
}

/// `(name, pattern)` pairs for known secret formats. Order matters: more
/// specific patterns (whole PEM blocks) run before generic ones.
const PATTERN_SOURCES: &[(&str, &str)] = &[
    // Whole PEM private-key blocks (header, base64 body, footer).
    (
        "private_key",
        r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----.*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|\z)",
    ),
    // Connection strings with inline credentials. The user may be empty
    // (`redis://:password@host`).
    (
        "connection_string",
        r"(?i)\b(?:postgres(?:ql)?|mysql|mariadb|mongodb(?:\+srv)?|redis|rediss|amqps?)://[^:/\s@]*:(?:[^/?#\s]+|[^@\s]+)@",
    ),
    // Credentials in any other URL (`https://user:password@host`).
    (
        "url_credentials",
        // Up to the last `@` before the path. The second form is for passwords
        // with a raw `?` or `#`; `host:3000?mail=a@b.com` has a port instead.
        r"(?i)\b[a-z][a-z0-9+.-]*://[^:/\s@]*:(?:[^/?#\s]+|[0-9]*[^0-9@/?#\s][^@/\s]*)@",
    ),
    // Vendor-prefixed API keys.
    ("anthropic_key", r"sk-ant-[A-Za-z0-9_-]{10,}"),
    ("openrouter_key", r"sk-or-[A-Za-z0-9_-]{10,}"),
    (
        "openai_stripe",
        r"\b(?:sk-proj-[A-Za-z0-9_-]{20,}|(?:sk|pk|rk)[-_](?:live_|test_)?[A-Za-z0-9]{20,}[A-Za-z0-9_-]*)",
    ),
    ("aws_access_key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
    (
        "aws_secret_key",
        r"(?i)(?:aws_secret|secret_?key|secret_?access)\S*\s*[:=]\s*[A-Za-z0-9/+=]{40}",
    ),
    ("github_token", r"\bgh[pousr]_[A-Za-z0-9_]{36,}"),
    ("github_pat_fine", r"\bgithub_pat_[A-Za-z0-9_]{22,}"),
    ("slack_token", r"\bxox[abposr]-[0-9A-Za-z-]{10,}"),
    ("google_oauth", r"\bya29\.[0-9A-Za-z_-]+"),
    ("google_api_key", r"\bAIza[0-9A-Za-z_-]{35}"),
    ("huggingface_token", r"\bhf_[A-Za-z0-9]{30,}"),
    (
        "jwt",
        r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]*",
    ),
    ("bearer_token", r"(?i)\bBearer\s+[A-Za-z0-9._~+/=-]{20,}"),
    ("basic_auth", r"(?i)\bBasic\s+[A-Za-z0-9+/=]{20,}"),
    // Labelled assignments: `api_key: ...`, `DB_PASSWORD=...`,
    // `"clientSecret": "..."`. The label may have any prefix, and a quoted
    // value is taken up to its closing quote, spaces included. The value must
    // be on the same line: a YAML key with a nested block has none.
    (
        GENERIC_SECRET,
        concat!(
            r"(?i)[\w.-]*",
            secret_label!(),
            r#"\\?["']?[ \t]*[:=][ \t]*(?:\\?"[^"\r\n]+"|'[^'\r\n]+'|\\?["']?[^\s"',;]+)"#
        ),
    ),
];

/// Detector name for labelled assignments and secret-named metadata keys.
const GENERIC_SECRET: &str = "generic_secret";

/// Metadata keys whose value is a secret whatever it looks like.
static SECRET_LABEL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    compile("secret_label", concat!(r"(?i)", secret_label!(), r"\s*$")).map(|(_, re)| re)
});

static BLOCKED_PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    PATTERN_SOURCES
        .iter()
        .filter_map(|(name, pat)| compile(name, pat))
        .collect()
});

/// Candidate tokens for the entropy check (base64 / url-safe alphabet).
static TOKEN_PATTERN: LazyLock<Option<Regex>> =
    LazyLock::new(|| compile("token", r"[A-Za-z0-9+/=_-]{20,}").map(|(_, re)| re));

/// Shannon entropy of `s` in bits per character.
fn calculate_entropy(s: &str) -> f64 {
    let len = s.chars().count();
    if len == 0 {
        return 0.0;
    }
    let mut counts: HashMap<char, usize> = HashMap::new();
    for c in s.chars() {
        *counts.entry(c).or_insert(0) += 1;
    }
    let len = len as f64;
    counts
        .values()
        .map(|&count| {
            let p = count as f64 / len;
            -p * p.log2()
        })
        .sum()
}

/// Heuristic: does this token look like a random secret?
fn is_high_entropy_blob(s: &str) -> bool {
    s.len() >= ENTROPY_MIN_LEN
        && s.bytes().any(|b| b.is_ascii_digit())
        && s.bytes().any(|b| b.is_ascii_alphabetic())
        && calculate_entropy(s) > ENTROPY_THRESHOLD
}

/// Result of sanitizing one string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sanitized {
    /// The text with secrets replaced.
    pub text: String,
    /// Names of the detectors that fired (sorted, deduplicated).
    pub detections: BTreeSet<&'static str>,
}

impl Sanitized {
    /// True if anything was redacted.
    pub fn redacted(&self) -> bool {
        !self.detections.is_empty()
    }
}

/// Redact secrets from `content`, reporting which detectors fired.
pub fn sanitize(content: &str) -> Sanitized {
    let mut detections = BTreeSet::new();
    let mut text = content.to_string();

    for (name, pattern) in BLOCKED_PATTERNS.iter() {
        if pattern.is_match(&text) {
            detections.insert(*name);
            text = pattern.replace_all(&text, REDACTED).into_owned();
        }
    }

    if let Some(token_re) = TOKEN_PATTERN.as_ref() {
        let mut hit = false;
        let replaced = token_re.replace_all(&text, |caps: &regex::Captures| {
            let token = caps.get(0).map_or("", |m| m.as_str());
            if is_high_entropy_blob(token) {
                hit = true;
                HIGH_ENTROPY_REDACTED.to_string()
            } else {
                token.to_string()
            }
        });
        if hit {
            text = replaced.into_owned();
            detections.insert("high_entropy_blob");
        }
    }

    Sanitized { text, detections }
}

/// Redact secrets anywhere inside a JSON value: strings and object keys are
/// sanitized, and the value of a secret-named key (`password`, `api_key`, ...)
/// is replaced whole, since on its own it has no label to give it away.
pub fn sanitize_json(value: Value, detections: &mut BTreeSet<&'static str>) -> Value {
    let mut clean = |s: &str| {
        let r = sanitize(s);
        detections.extend(r.detections);
        r.text
    };
    match value {
        Value::String(s) => Value::String(clean(&s)),
        Value::Array(items) => items
            .into_iter()
            .map(|v| sanitize_json(v, detections))
            .collect(),
        Value::Object(map) => map
            .into_iter()
            .map(|(k, v)| {
                let v = sanitize_entry(&k, v, detections);
                let k = sanitize_json(Value::String(k), detections);
                (k.as_str().unwrap_or_default().to_string(), v)
            })
            .collect(),
        other => other,
    }
}

/// [`sanitize_json`] for the value stored under `key`.
pub fn sanitize_entry(key: &str, value: Value, detections: &mut BTreeSet<&'static str>) -> Value {
    let empty = matches!(value, Value::Null | Value::Bool(_)) || value == "";
    if !empty && SECRET_LABEL.as_ref().is_some_and(|re| re.is_match(key)) {
        detections.insert(GENERIC_SECRET);
        return Value::String(REDACTED.into());
    }
    sanitize_json(value, detections)
}

/// Convenience wrapper returning only the sanitized text.
#[cfg(test)]
pub fn sanitize_content(content: &str) -> String {
    sanitize(content).text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_patterns_compile() {
        assert_eq!(BLOCKED_PATTERNS.len(), PATTERN_SOURCES.len());
        assert!(TOKEN_PATTERN.is_some());
    }

    #[test]
    fn api_key_assignment() {
        let s = sanitize("My API key is api_key: sk-1234567890abcdefghij");
        assert!(s.text.contains(REDACTED));
        assert!(!s.text.contains("sk-1234567890"));
        assert!(s.redacted());
    }

    #[test]
    fn github_token() {
        let s = sanitize_content("Token ghp_1234567890abcdefghij1234567890abcdef here");
        assert!(s.contains(REDACTED));
        assert!(!s.contains("ghp_"));
    }

    #[test]
    fn bearer_jwt_fully_removed() {
        let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U";
        let s = sanitize_content(&format!("Authorization: Bearer {jwt}"));
        assert!(s.contains(REDACTED));
        assert!(!s.contains("dozjgNryP4J3"), "JWT signature leaked: {s}");
        let s = sanitize_content(&format!("raw jwt {jwt}"));
        assert!(!s.contains("eyJzdWIi"), "bare JWT leaked: {s}");
    }

    #[test]
    fn private_key_block_fully_removed() {
        let pem = "before\n-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEAx1x2\nabcDEF\n-----END RSA PRIVATE KEY-----\nafter";
        let s = sanitize_content(pem);
        assert!(s.starts_with("before\n"));
        assert!(s.ends_with("\nafter"));
        assert!(!s.contains("MIIEow"));
        assert!(!s.contains("abcDEF"));
    }

    #[test]
    fn connection_string_password() {
        let s = sanitize_content("db at postgres://admin:hunter2@db.internal:5432/app");
        assert!(!s.contains("hunter2"));
        assert!(s.contains("db.internal"));
    }

    #[test]
    fn credentials_in_urls() {
        for (text, kept) in [
            ("redis://:hunter2@cache:6379/0", "cache:6379/0"),
            ("https://bob:hunter2@git.example/x.git", "git.example/x.git"),
        ] {
            let s = sanitize_content(text);
            assert!(!s.contains("hunter2"), "{s}");
            assert!(s.ends_with(kept), "{s}");
        }
        for text in [
            "http://localhost:8000/api/v2",
            "http://localhost:8000/mail/bob@example.com",
            "see http://localhost:3000?mail=a@b.com for it",
            "git@github.com:AndrewAltimit/Media.git",
        ] {
            assert_eq!(sanitize_content(text), text);
        }
    }

    #[test]
    fn odd_characters_in_url_passwords() {
        for text in [
            "https://user:p@ss@host/x",
            "https://user:p#ss@host/x",
            "https://user:a?ss@host/x",
            "postgres://user:p@ss@host/x",
        ] {
            assert_eq!(sanitize_content(text), "[REDACTED]host/x", "{text}");
        }
    }

    #[test]
    fn prefixed_and_quoted_assignments() {
        for text in [
            "DB_PASSWORD=hunter2",
            "export OPENAI_API_KEY=hunter2",
            "clientSecret: hunter2",
            "spring.datasource.password=hunter2",
            r#"{"db_password": "hunter2"}"#,
            r#"{\"password\": \"hunter2\"}"#,
            r#"password = "correct hunter2 staple""#,
            "password: 'a,hunter2'",
            "password: \"hunter2",
            "SECRET_KEY=hunter2",
            "aws_secret_key: hunter2",
            "DB_PASSWORD_PROD=hunter2",
            "passwords = hunter2",
        ] {
            let s = sanitize(text);
            assert!(!s.text.contains("hunter2"), "{text} -> {}", s.text);
            assert!(!s.text.contains("staple"), "{text} -> {}", s.text);
            assert!(s.detections.contains(GENERIC_SECRET));
        }
        for text in [
            "access_token:\n  type: string",
            "secrets:\n  - db",
            "token_type: bearer",
            "secret_name: db",
            "PASSWORD_FILE=/run/pw",
        ] {
            assert_eq!(sanitize_content(text), text);
        }
        // An empty value is not a secret, and must not swallow what follows.
        let text = r#"password="" then "public""#;
        assert_eq!(sanitize_content(text), text);
    }

    #[test]
    fn pgp_private_key_block() {
        let s = sanitize_content(
            "-----BEGIN PGP PRIVATE KEY BLOCK-----\n\nlQdGBF\n=abcd\n-----END PGP PRIVATE KEY BLOCK-----\nafter",
        );
        assert_eq!(s, "[REDACTED]\nafter");
    }

    #[test]
    fn json_values_under_secret_keys() {
        let mut found = BTreeSet::new();
        let v = sanitize_json(
            serde_json::json!({
                "db": {"password": "hunter2", "pin_token": 1234, "port": 5432},
                "notes": ["token=hunter2", "fine"],
                "max_tokens": 4096,
                "secret_key": "hunter2",
                "passwords": ["hunter2"],
                "secrets": {"x": "hunter2"},
                "has_password": true,
                "token": null
            }),
            &mut found,
        );
        assert_eq!(
            v,
            serde_json::json!({
                "db": {"password": "[REDACTED]", "pin_token": "[REDACTED]", "port": 5432},
                "notes": ["[REDACTED]", "fine"],
                "max_tokens": 4096,
                "secret_key": "[REDACTED]",
                "passwords": "[REDACTED]",
                "secrets": "[REDACTED]",
                "has_password": true,
                "token": null
            })
        );
        assert_eq!(found, BTreeSet::from([GENERIC_SECRET]));
    }

    #[test]
    fn vendor_keys() {
        for secret in [
            "sk-ant-api03-abcdefghijklmnopqrstuvwxyz",
            "sk-or-v1-abcdefghijklmnopqrstuvwxyz",
            "sk-proj-aaaaaaaaaa_bbbbbbbbbb-cccc",
            "sk-aaaaaaaaaaaaaaaaaaaaaaaa_tail",
            "AKIAIOSFODNN7EXAMPLE",
            "xoxb-1234567890-abcdefghij",
            "AIzaSyA1234567890abcdefghijklmnopqrstuv",
            "hf_abcdefghijklmnopqrstuvwxyz0123456789",
        ] {
            let s = sanitize(&format!("value {secret} end"));
            assert!(!s.text.contains(secret), "leaked {secret}: {}", s.text);
            assert!(s.text.starts_with("value ") && s.text.ends_with(" end"));
        }
    }

    #[test]
    fn high_entropy_blob_redacted() {
        let s = sanitize("blob: Zx8Qp2Lm9Vt4Rw7Ky1Hs6Nd3Jb5Fg0Ac");
        assert!(s.text.contains(HIGH_ENTROPY_REDACTED), "{}", s.text);
        assert!(s.detections.contains("high_entropy_blob"));
    }

    #[test]
    fn ordinary_text_preserved() {
        for text in [
            "Hello world.",
            "All MCP servers use the mcp-core crate for transport",
            "See tools/mcp/mcp_agentcore_memory/src/server for the tool definitions",
            "commit 5109927a3f0c9b1e2d4f6a8b0c2d4e6f8a0b2c4d fixed it",
            "uuid 550e8400-e29b-41d4-a716-446655440000",
            "max_tokens: 4096 was used",
            "the token budget matters",
            "secret_name and token_type: bearer",
        ] {
            let s = sanitize(text);
            assert_eq!(s.text, text, "altered: {text}");
            assert!(!s.redacted());
        }
    }

    #[test]
    fn entropy_math() {
        assert_eq!(calculate_entropy(""), 0.0);
        assert_eq!(calculate_entropy("aaaa"), 0.0);
        assert!((calculate_entropy("ab") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn non_ascii_does_not_panic() {
        let s = sanitize("password: \u{00e9}\u{00e8}\u{4e2d}\u{6587} and more \u{4e2d}");
        assert!(s.text.contains(REDACTED));
    }
}
