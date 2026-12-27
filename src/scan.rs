//! Finds every file oxc can parse as JS/JSX/TS/TSX under a root directory, skipping the
//! usual noise (`node_modules`, build output, type declaration files) and respecting
//! `.gitignore`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ignore::WalkBuilder;
use oxc_span::SourceType;

pub fn collect_source_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    let walker = WalkBuilder::new(root).hidden(false).build();
    for entry in walker {
        let entry = entry.context("walking directory tree")?;
        let path = entry.path();

        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }

        // SourceType::from_path tells us, from the extension alone, whether oxc can parse
        // this file at all — that's the whole trick to supporting .js/.jsx/.ts/.tsx uniformly.
        if SourceType::from_path(path).is_ok() {
            let path_str = path.to_string_lossy();
            if path_str.contains("node_modules")
                || path_str.contains("/.next/")
                || path_str.contains("/dist/")
                || path_str.contains("/build/")
                || path_str.ends_with(".d.ts")
            {
                continue;
            }
            // Canonicalize so every path in the pipeline — scanned files, resolved imports,
            // graph keys — is the same absolute form. Without this, a relative `root` (e.g.
            // scanning "." or "./app") produces scanned-file paths like "./app/foo.tsx" while
            // the resolver (which joins against an already-canonicalized project root) produces
            // "/abs/project/app/foo.tsx" for the very same file, so the import graph's
            // HashMap lookups silently miss and cross-file rules never fire.
            let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            files.push(canonical);
        }
    }

    Ok(files)
}
