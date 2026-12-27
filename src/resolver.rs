//! Best-effort resolution of import specifiers to real files on disk.
//!
//! Two kinds of specifiers matter for the import graph:
//!   - relative (`./foo`, `../bar/baz`) — resolved straight against the importing file's dir.
//!   - aliased (`@/components/Button`) — resolved via the `paths` map in `tsconfig.json`
//!     (or `jsconfig.json` for plain-JS projects), which is how most Next.js projects set up
//!     their `@/*` convention.
//!
//! Anything else (a bare package name like `"react"` or `"zustand"`) is left alone — we don't
//! want to walk into `node_modules`, and those imports are never a server/client boundary issue
//! in the project's own code.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

const RESOLVABLE_EXTENSIONS: &[&str] = &["ts", "tsx", "js", "jsx", "mjs", "cjs"];

#[derive(Debug, Default)]
pub struct PathAliases {
    /// Each entry is (prefix without the trailing `/*`, absolute directory it maps to).
    /// Sorted longest-prefix-first so the most specific alias wins.
    entries: Vec<(String, PathBuf)>,
}

#[derive(Deserialize)]
struct TsConfig {
    #[serde(rename = "compilerOptions")]
    compiler_options: Option<CompilerOptions>,
}

#[derive(Deserialize)]
struct CompilerOptions {
    #[serde(rename = "baseUrl")]
    base_url: Option<String>,
    paths: Option<HashMap<String, Vec<String>>>,
}

impl PathAliases {
    /// Looks for `tsconfig.json`, falling back to `jsconfig.json`, directly under `project_root`.
    /// Missing or unparsable config files just mean "no aliases" rather than a hard error —
    /// this is a convenience feature, not a correctness requirement.
    pub fn load(project_root: &Path) -> Self {
        for filename in ["tsconfig.json", "jsconfig.json"] {
            let config_path = project_root.join(filename);
            if let Ok(text) = std::fs::read_to_string(&config_path)
                && let Some(aliases) = Self::parse(&text, project_root) {
                    return aliases;
                }
        }
        Self::default()
    }

    fn parse(text: &str, project_root: &Path) -> Option<Self> {
        // tsconfig.json commonly has comments and trailing commas, which plain serde_json
        // rejects. Strip the obviously-safe cases (line comments) before parsing; good enough
        // for an MVP without pulling in a full JSONC parser.
        let cleaned = strip_json_comments(text);
        let config: TsConfig = serde_json::from_str(&cleaned).ok()?;
        let compiler_options = config.compiler_options?;
        let paths = compiler_options.paths?;
        let base_url = compiler_options.base_url.unwrap_or_else(|| ".".to_string());
        let base_dir = normalize(&project_root.join(base_url));

        let mut entries = Vec::new();
        for (pattern, targets) in paths {
            let Some(target) = targets.first() else { continue };
            // Only the common `"prefix/*": ["real/path/*"]` shape is supported.
            let prefix = pattern.trim_end_matches("/*").trim_end_matches('*');
            let target_dir = target.trim_end_matches("/*").trim_end_matches('*');
            entries.push((prefix.to_string(), normalize(&base_dir.join(target_dir))));
        }
        entries.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

        Some(PathAliases { entries })
    }

    fn resolve_alias(&self, specifier: &str) -> Option<PathBuf> {
        for (prefix, target_dir) in &self.entries {
            if let Some(rest) = specifier.strip_prefix(prefix.as_str()) {
                // `rest` starts with '/' (e.g. "@/lib/db" minus prefix "@" = "/lib/db").
                // `PathBuf::join` on an absolute-looking component replaces the base entirely,
                // so the leading separator must be stripped before joining.
                let rest = rest.trim_start_matches('/');
                return Some(target_dir.join(rest));
            }
        }
        None
    }
}

/// Collapses `.` and redundant separators in a path without requiring it to exist on disk
/// (unlike `Path::canonicalize`), purely so reported paths and resolved chains read cleanly.
fn normalize(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            other => result.push(other.as_os_str()),
        }
    }
    result
}

fn strip_json_comments(text: &str) -> String {
    text.lines()
        .map(|line| {
            // Naive: doesn't understand `//` inside a string literal. Fine for tsconfig files,
            // which in practice don't put `//` inside path strings.
            match line.find("//") {
                Some(idx) => &line[..idx],
                None => line,
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace(",\n}", "\n}")
        .replace(",\n]", "\n]")
}

/// Resolves one import specifier found in `importing_file` to an actual file path, if it
/// points somewhere inside the project (relative import or tsconfig alias). Returns `None`
/// for bare package specifiers (`"react"`, `"zustand"`, ...).
pub fn resolve_import(importing_file: &Path, specifier: &str, aliases: &PathAliases) -> Option<PathBuf> {
    let base = if specifier.starts_with('.') {
        importing_file.parent()?.join(specifier)
    } else { aliases.resolve_alias(specifier)? };

    resolve_to_existing_file(&base)
}

/// Given a path with no (or the wrong) extension, tries the real on-disk candidates: the path
/// itself, the path with each resolvable extension appended, and `path/index.<ext>` for
/// directory imports.
fn resolve_to_existing_file(base: &Path) -> Option<PathBuf> {
    if base.is_file() {
        return Some(base.to_path_buf());
    }

    for ext in RESOLVABLE_EXTENSIONS {
        let candidate = base.with_extension(ext);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    for ext in RESOLVABLE_EXTENSIONS {
        let candidate = base.join(format!("index.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}
