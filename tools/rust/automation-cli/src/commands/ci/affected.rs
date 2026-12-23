//! Which Rust crates a change affects, so CI can skip the rest.
//!
//! Active only when `CI_CHANGED_SINCE` names a git ref or commit. A crate is
//! affected if a file in its directory changed, or if a crate it depends on by
//! path is affected. Whenever that cannot be worked out, every crate is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use super::stages::Workspace;
use crate::shared::{output, process};

const SINCE_VAR: &str = "CI_CHANGED_SINCE";
const RUST_CI_DOCKERFILE: &str = "docker/rust-ci.Dockerfile";

/// The crates to check.
pub enum Affected {
    /// No filter.
    All,
    /// Only these crate or workspace directories, relative to the project root.
    Only(BTreeSet<String>),
}

impl Affected {
    pub fn from_env(root: &Path) -> Self {
        let Ok(since) = std::env::var(SINCE_VAR) else {
            return Affected::All;
        };
        let since = since.trim();
        if since.is_empty() {
            return Affected::All;
        }
        let affected = Self::since(root, since);
        match &affected {
            Affected::All => output::warn(&format!(
                "checking every Rust crate, not only those changed since {since}"
            )),
            Affected::Only(dirs) => output::info(&format!(
                "Rust crates affected since {since}: {}",
                if dirs.is_empty() {
                    "none".to_string()
                } else {
                    dirs.iter().cloned().collect::<Vec<_>>().join(", ")
                }
            )),
        }
        affected
    }

    fn since(root: &Path, since: &str) -> Self {
        let root_arg = root.to_string_lossy();
        let range = format!("{since}...HEAD");
        let diff = |extra: &[&str]| {
            let mut args = vec![
                "-C",
                &root_arg,
                "diff",
                "--name-only",
                "--no-renames",
                &range,
            ];
            args.extend_from_slice(extra);
            process::run_capture("git", &args)
        };
        // A different Rust version can break any crate.
        let version = diff(&["-G", "^FROM ", "--", RUST_CI_DOCKERFILE]);
        match (diff(&[]), version) {
            (Ok(files), Ok(version)) if version.trim().is_empty() => {
                Affected::Only(affected(&files, &dependencies(root)))
            },
            (Ok(_), Ok(_)) => {
                output::info("the Rust version changed");
                Affected::All
            },
            (Err(e), _) | (_, Err(e)) => {
                output::warn(&format!("cannot list the changed files: {e}"));
                Affected::All
            },
        }
    }

    pub fn includes(&self, dir: &str) -> bool {
        match self {
            Affected::All => true,
            Affected::Only(dirs) => dirs.contains(dir),
        }
    }
}

/// Every crate or workspace directory with the ones it depends on by path.
type Dependencies = BTreeMap<String, BTreeSet<String>>;

fn dependencies(root: &Path) -> Dependencies {
    let mut units: BTreeSet<String> = Workspace::ALL
        .iter()
        .map(|w| w.path().to_string())
        .collect();
    for base in ["tools/rust", "tools/mcp"] {
        let names = super::crate_dirs(&root.join(base)).unwrap_or_default();
        units.extend(names.into_iter().map(|n| format!("{base}/{n}")));
    }
    units
        .iter()
        .map(|unit| {
            let mut deps = BTreeSet::new();
            for manifest in manifests(&root.join(unit), 3) {
                let text = std::fs::read_to_string(&manifest).unwrap_or_default();
                let dir = manifest.parent().unwrap_or(root);
                for path in path_values(&text) {
                    let target = normalize(&dir.join(path));
                    let owner = target
                        .strip_prefix(normalize(root))
                        .ok()
                        .and_then(|p| owner(&slashes(p), units.iter()));
                    deps.extend(owner.filter(|o| o != unit));
                }
            }
            (unit.clone(), deps)
        })
        .collect()
}

/// `Cargo.toml` files at most `depth` directories below `dir`.
fn manifests(dir: &Path, depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let manifest = dir.join("Cargo.toml");
    if manifest.is_file() {
        found.push(manifest);
    }
    if depth > 0
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        for path in entries.flatten().map(|e| e.path()) {
            let skip = path
                .file_name()
                .is_some_and(|n| n == "target" || n == "node_modules");
            if path.is_dir() && !skip {
                found.extend(manifests(&path, depth - 1));
            }
        }
    }
    found
}

/// Values of the `path = "..."` keys in a manifest.
fn path_values(manifest: &str) -> Vec<&str> {
    let mut values = Vec::new();
    for line in manifest.lines() {
        let line = line.trim_start();
        if line.starts_with('#') {
            continue;
        }
        for (i, _) in line.match_indices("path") {
            let own_key =
                !line[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '-');
            let value = line[i + 4..]
                .trim_start()
                .strip_prefix('=')
                .map(str::trim_start);
            if own_key
                && let Some(value) = value.and_then(|v| v.strip_prefix('"'))
                && let Some((value, _)) = value.split_once('"')
            {
                values.push(value);
            }
        }
    }
    values
}

/// Resolve `.` and `..` without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            },
            Component::CurDir => {},
            other => out.push(other),
        }
    }
    out
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The unit whose directory contains `path`.
fn owner<'a>(path: &str, mut units: impl Iterator<Item = &'a String>) -> Option<String> {
    units
        .find(|u| {
            path.strip_prefix(u.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .cloned()
}

fn affected(files: &str, deps: &Dependencies) -> BTreeSet<String> {
    let mut hit = BTreeSet::new();
    // Docs cannot break a dependent, and in the large package workspaces they
    // are not worth a run. Elsewhere they can be doc tests, and checks are quick.
    let mut spreading = BTreeSet::new();
    for file in files.lines() {
        let Some(unit) = owner(file, deps.keys()) else {
            continue;
        };
        let doc = file.ends_with(".md") || file.ends_with(".tex");
        if !doc {
            spreading.insert(unit.clone());
        }
        if !doc || unit.starts_with("tools/") {
            hit.insert(unit);
        }
    }
    loop {
        let more: Vec<String> = deps
            .iter()
            .filter(|(unit, on)| !spreading.contains(*unit) && !on.is_disjoint(&spreading))
            .map(|(unit, _)| unit.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        spreading.extend(more);
    }
    hit.extend(spreading);
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real repository layout.
    fn deps() -> Dependencies {
        dependencies(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }

    fn names(files: &str) -> Vec<String> {
        affected(files, &deps()).into_iter().collect()
    }

    #[test]
    fn a_change_affects_its_crate_and_dependents() {
        assert_eq!(
            names("tools/mcp/mcp_blender/scripts/render.py"),
            ["tools/mcp/mcp_blender"]
        );
        assert_eq!(
            names("tools/rust/trust-common/src/level.rs"),
            [
                "tools/rust/automation-cli",
                "tools/rust/board-manager",
                "tools/rust/github-agents-cli",
                "tools/rust/trust-common",
            ]
        );
        // Transitive: wrapper-common -> gh-validator -> automation-cli.
        let hit = names("tools/rust/wrapper-common/src/lib.rs");
        assert!(
            hit.contains(&"tools/rust/automation-cli".to_string()),
            "{hit:?}"
        );
        assert!(!hit.iter().any(|d| d.starts_with("packages/")), "{hit:?}");
    }

    #[test]
    fn mcp_core_affects_every_server_but_no_package() {
        let hit = names("tools/mcp/mcp_core_rust/crates/mcp-core/src/lib.rs");
        let all: Vec<String> = deps()
            .into_keys()
            .filter(|d| d.starts_with("tools/mcp/"))
            .collect();
        assert_eq!(hit, all);
    }

    #[test]
    fn packages_reach_the_server_that_uses_them() {
        assert_eq!(
            names("packages/bioforge/crates/bioforge-hal/src/lib.rs"),
            ["packages/bioforge", "tools/mcp/mcp_bioforge"]
        );
    }

    #[test]
    fn docs_do_not_spread() {
        assert_eq!(
            names("tools/mcp/mcp_core_rust/README.md"),
            ["tools/mcp/mcp_core_rust"]
        );
        assert!(names("packages/sleeper_agents/README.md\ndocs/README.md\nREADME.md").is_empty());
    }

    #[test]
    fn unknown_base_means_everything() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let missing = "0000000000000000000000000000000000000000";
        assert!(matches!(Affected::since(root, missing), Affected::All));
        assert!(Affected::All.includes("anything"));
        assert!(!Affected::Only(BTreeSet::new()).includes("tools/rust/git-guard"));
    }

    #[test]
    fn path_keys_only() {
        let toml = "a = { path = \"../a\" }\n# b = { path = \"../b\" }\nmy_path = \"../c\"\npath=\"src/main.rs\"\n";
        assert_eq!(path_values(toml), ["../a", "src/main.rs"]);
    }
}
