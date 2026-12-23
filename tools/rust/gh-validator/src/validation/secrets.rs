//! Secret masking.
//!
//! Secrets are found by:
//! 1. values of environment variables named in the config,
//! 2. values of environment variables matching the config's auto-detection
//!    globs (and `MASK_ENV_VARS`, for backward compatibility),
//! 3. regex patterns from the config, and
//! 4. a **built-in baseline** of token formats and variables that is always
//!    active. The config is discovered from the working directory, so a
//!    weakened `.secrets.yaml` planted in a checkout cannot turn masking off
//!    for the most important credentials.

use crate::config::Config;
use regex::Regex;
use std::sync::LazyLock;

/// Environment variables that are always masked.
const BUILTIN_SECRET_VARS: &[&str] = &[
    "GITHUB_TOKEN",
    "GH_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "ANTHROPIC_API_KEY",
    "OPENROUTER_API_KEY",
];

/// Minimum length for the built-in variables. Not taken from the config,
/// where a huge `minimum_secret_length` would switch them off.
const BUILTIN_MIN_LENGTH: usize = 4;

/// Token formats that are always masked (name, pattern). No leading `\b`:
/// in JSON, `\n` before a token puts a word character in front of it.
static BUILTIN_PATTERNS: LazyLock<Vec<(String, Regex)>> = LazyLock::new(|| {
    [
        (
            "GITHUB_TOKEN",
            // `ghs_` tokens can be JWTs (with `.`, `-` and `_`) since 2026.
            r"(?:gh[opru]_[A-Za-z0-9]{36,}|ghs_[A-Za-z0-9._\-]{36,})",
        ),
        ("GITHUB_PAT", r"github_pat_[A-Za-z0-9_]{22,}"),
        ("AWS_ACCESS_KEY", r"(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
        ("ANTHROPIC_API_KEY", r"sk-ant-[A-Za-z0-9_\-]{20,}"),
        ("SLACK_TOKEN", r"xox[abprs]-[A-Za-z0-9\-]{10,}"),
        (
            "PRIVATE_KEY_BLOCK",
            r"-----BEGIN[A-Z ]*PRIVATE KEY-----[\s\S]*?-----END[A-Z ]*PRIVATE KEY-----",
        ),
    ]
    .iter()
    .map(|(name, pattern)| {
        (
            (*name).to_string(),
            Regex::new(pattern).expect("static regex"),
        )
    })
    .collect()
});

/// Masks secrets in text.
pub struct SecretMasker {
    /// (variable name, secret value), longest value first.
    secrets: Vec<(String, String)>,
    /// (pattern name, regex): built-ins, then config patterns. An outdated
    /// config pattern must not cut a token in half before the built-in
    /// pattern can match all of it.
    patterns: Vec<(String, Regex)>,
    mask_format: String,
    log_masked: bool,
}

impl SecretMasker {
    /// Build a masker from config and the current environment.
    pub fn new(config: &Config) -> Self {
        Self::from_env(
            config,
            std::env::vars_os().map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.to_string_lossy().into_owned(),
                )
            }),
        )
    }

    /// Build a masker from config and an explicit environment (testable
    /// without mutating the process environment).
    pub fn from_env(config: &Config, env: impl IntoIterator<Item = (String, String)>) -> Self {
        let env: Vec<(String, String)> = env.into_iter().collect();
        let lookup = |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        let min_length = config.settings.minimum_secret_length.max(1);
        let mut secrets: Vec<(String, String)> = Vec::new();
        let mut add = |name: &str, value: String, min_length: usize| {
            // A trailing newline (`$(cat file)` leaves none, YAML blocks do)
            // is not part of the secret as it appears in text.
            let value = value.trim();
            if value.len() < min_length || secrets.iter().any(|(n, _)| n == name) {
                return;
            }
            // The same value inside a JSON payload.
            let escaped = json_escape(value);
            if escaped != value {
                secrets.push((name.to_string(), escaped));
            }
            secrets.push((name.to_string(), value.to_string()));
        };

        for name in BUILTIN_SECRET_VARS {
            if let Some(value) = lookup(name) {
                add(name, value, min_length.min(BUILTIN_MIN_LENGTH));
            }
        }
        for name in &config.environment_variables {
            if let Some(value) = lookup(name) {
                add(name, value, min_length);
            }
        }
        if config.auto_detection.enabled {
            for (key, value) in &env {
                if config.should_auto_detect(key) {
                    add(key, value.clone(), min_length);
                }
            }
        }
        if let Some(list) = lookup("MASK_ENV_VARS") {
            for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                if let Some(value) = lookup(name) {
                    add(name, value, min_length);
                }
            }
        }
        // Mask longer values first so a secret containing another secret is
        // replaced as a whole.
        secrets.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));

        let mut patterns = BUILTIN_PATTERNS.clone();
        patterns.extend(config.compile_patterns());

        Self {
            secrets,
            patterns,
            mask_format: config.settings.mask_format.clone(),
            log_masked: config.settings.log_masked_secrets,
        }
    }

    /// Only the built-in token formats: needs neither config nor
    /// environment.
    pub fn builtin_patterns() -> Self {
        Self::from_env(&Config::default(), std::iter::empty())
    }

    /// Do not report masked names on stderr.
    pub fn quiet(mut self) -> Self {
        self.log_masked = false;
        self
    }

    fn mask_for(&self, name: &str) -> String {
        self.mask_format.replace("{name}", name)
    }

    /// Mask all secrets in `text`. Returns (masked text, changed).
    pub fn mask(&self, text: &str) -> (String, bool) {
        let mut result = text.to_string();
        let mut modified = false;

        for (name, value) in &self.secrets {
            if result.contains(value.as_str()) {
                result = result.replace(value.as_str(), &self.mask_for(name));
                modified = true;
                if self.log_masked {
                    eprintln!("[gh-validator] Masked secret: {name}");
                }
            }
        }
        for (name, regex) in &self.patterns {
            if regex.is_match(&result) {
                let mask = self.mask_for(name);
                result = regex
                    .replace_all(&result, regex::NoExpand(&mask))
                    .into_owned();
                modified = true;
                if self.log_masked {
                    eprintln!("[gh-validator] Masked pattern: {name}");
                }
            }
        }
        (result, modified)
    }

    /// Whether `text` contains any secret (no output).
    pub fn contains_secret(&self, text: &str) -> bool {
        self.secrets.iter().any(|(_, v)| text.contains(v.as_str()))
            || self.patterns.iter().any(|(_, r)| r.is_match(text))
    }

    /// Mask every argument. Returns (masked args, any changed).
    pub fn mask_args(&self, args: &[String]) -> (Vec<String>, bool) {
        self.mask_args_except(args, &[])
    }

    /// Mask every argument except those at the indexes in `keep`.
    pub fn mask_args_except(&self, args: &[String], keep: &[usize]) -> (Vec<String>, bool) {
        let mut modified = false;
        let masked = args
            .iter()
            .enumerate()
            .map(|(i, arg)| {
                if keep.contains(&i) {
                    return arg.clone();
                }
                let (m, changed) = self.mask(arg);
                modified |= changed;
                m
            })
            .collect();
        (masked, modified)
    }
}

/// `value` as it appears inside a JSON string.
fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::types::{AutoDetection, PatternDef, Settings};

    fn config() -> Config {
        Config {
            environment_variables: vec!["TEST_SECRET".to_string()],
            patterns: vec![PatternDef {
                name: "CUSTOM".to_string(),
                pattern: r"custom_[a-z]{8}".to_string(),
                description: None,
            }],
            auto_detection: AutoDetection {
                enabled: true,
                include_patterns: vec!["*_TOKEN".to_string(), "*_SECRET".to_string()],
                exclude_patterns: vec!["PUBLIC_*".to_string()],
            },
            settings: Settings {
                log_masked_secrets: false,
                ..Settings::default()
            },
            ..Config::default()
        }
    }

    fn env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn masks_configured_env_var() {
        let m = SecretMasker::from_env(&config(), env(&[("TEST_SECRET", "my-super-secret")]));
        let (out, changed) = m.mask("The secret is my-super-secret here");
        assert!(changed);
        assert_eq!(out, "The secret is [MASKED_TEST_SECRET] here");
    }

    #[test]
    fn auto_detection_and_excludes() {
        let m = SecretMasker::from_env(
            &config(),
            env(&[
                ("MY_API_TOKEN", "auto-token-value"),
                ("PUBLIC_TOKEN", "visible"),
            ]),
        );
        assert_eq!(m.mask("x auto-token-value").0, "x [MASKED_MY_API_TOKEN]");
        assert!(!m.mask("x visible").1);
    }

    #[test]
    fn mask_env_vars_compat() {
        let m = SecretMasker::from_env(
            &config(),
            env(&[("MASK_ENV_VARS", "FOO, BAR"), ("FOO", "foo-value-1")]),
        );
        assert_eq!(m.mask("foo-value-1").0, "[MASKED_FOO]");
    }

    #[test]
    fn longest_secret_first() {
        let m = SecretMasker::from_env(
            &config(),
            env(&[("A_TOKEN", "secret"), ("B_TOKEN", "supersecret")]),
        );
        assert_eq!(m.mask("supersecret").0, "[MASKED_B_TOKEN]");
    }

    #[test]
    fn builtin_vars_and_patterns_always_apply() {
        // Even an empty config masks GitHub tokens.
        let empty = Config::default();
        let m = SecretMasker::from_env(&empty, env(&[("GH_TOKEN", "gho_short")]));
        assert_eq!(m.mask("t=gho_short").0, "t=[MASKED_GH_TOKEN]");

        let token = format!("ghp_{}", "a".repeat(36));
        assert_eq!(m.mask(&token).0, "[MASKED_GITHUB_TOKEN]");
        assert_eq!(m.mask("AKIAIOSFODNN7EXAMPLE").0, "[MASKED_AWS_ACCESS_KEY]");
        let key = "-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n-----END OPENSSH PRIVATE KEY-----";
        assert_eq!(m.mask(key).0, "[MASKED_PRIVATE_KEY_BLOCK]");
        assert!(m.contains_secret(&token));
        assert!(!m.contains_secret("nothing here"));
    }

    #[test]
    fn stateless_installation_tokens_are_masked_whole() {
        let part = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9abcdef";
        let token = format!("ghs_{part}.{part}_-x.{part}-sig");
        let m = SecretMasker::from_env(&Config::default(), env(&[]));
        assert_eq!(m.mask(&format!("t {token}!")).0, "t [MASKED_GITHUB_TOKEN]!");

        // An old-style config pattern must not leave the tail behind.
        let mut cfg = config();
        cfg.patterns[0].pattern = "ghs_[A-Za-z0-9]{36}".to_string();
        let m = SecretMasker::from_env(&cfg, env(&[]));
        assert_eq!(m.mask(&token).0, "[MASKED_GITHUB_TOKEN]");
    }

    #[test]
    fn tokens_after_a_json_escape_are_masked() {
        let m = SecretMasker::from_env(&Config::default(), env(&[]));
        let json = format!(r#"{{"body":"token:\nghp_{}"}}"#, "a".repeat(36));
        assert_eq!(
            m.mask(&json).0,
            r#"{"body":"token:\n[MASKED_GITHUB_TOKEN]"}"#
        );
    }

    #[test]
    fn values_match_without_trailing_newline_and_json_escaped() {
        let m = SecretMasker::from_env(&config(), env(&[("TEST_SECRET", "line\"1\nline2\n")]));
        assert_eq!(m.mask("x line\"1\nline2 y").0, "x [MASKED_TEST_SECRET] y");
        assert_eq!(
            m.mask(r#"{"b":"line\"1\nline2"}"#).0,
            r#"{"b":"[MASKED_TEST_SECRET]"}"#
        );
    }

    #[test]
    fn config_cannot_switch_builtin_variables_off() {
        let mut cfg = Config::default();
        cfg.settings.minimum_secret_length = 100_000;
        let m = SecretMasker::from_env(&cfg, env(&[("OPENROUTER_API_KEY", "abcdefgh")]));
        assert_eq!(m.mask("abcdefgh").0, "[MASKED_OPENROUTER_API_KEY]");
    }

    #[test]
    fn config_patterns_apply() {
        let m = SecretMasker::from_env(&config(), env(&[]));
        assert_eq!(m.mask("x custom_abcdefgh").0, "x [MASKED_CUSTOM]");
    }

    #[test]
    fn mask_format_is_not_a_regex_template() {
        let mut cfg = config();
        cfg.settings.mask_format = "$1 {name}".to_string();
        let m = SecretMasker::from_env(&cfg, env(&[]));
        assert_eq!(m.mask("custom_abcdefgh").0, "$1 CUSTOM");
    }

    #[test]
    fn short_values_are_ignored() {
        let m = SecretMasker::from_env(&config(), env(&[("X_TOKEN", "abc")]));
        assert!(!m.mask("abc").1);
    }

    #[test]
    fn mask_args_reports_change() {
        let m = SecretMasker::from_env(&config(), env(&[("TEST_SECRET", "hunter22")]));
        let (args, changed) = m.mask_args(&["--body".to_string(), "pw hunter22".to_string()]);
        assert!(changed);
        assert_eq!(args[1], "pw [MASKED_TEST_SECRET]");
    }
}
