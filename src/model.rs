//! Shared data types used across the scanner, parser and rules.

use std::path::PathBuf;

/// Whether a file is treated as a Next.js Server Component (the default) or a Client
/// Component (opted in via the `'use client'` directive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentKind {
    Server,
    Client,
}

/// One fact extracted from a single parsed file. This is the unit of work that rules
/// operate on, and the unit of information stored in the project-wide import graph.
#[derive(Debug, Clone)]
pub struct FileFacts {
    pub path: PathBuf,
    pub kind: ComponentKind,
    /// True if the file has `import 'server-only'` (or `require('server-only')`) anywhere
    /// at the top level — Next.js's own convention for marking server-only modules.
    pub imports_server_only: bool,
    /// Absolute paths this file imports, resolved as best-effort (relative imports and
    /// `tsconfig.json` path aliases); bare package imports (e.g. `"react"`) are skipped.
    pub local_imports: Vec<PathBuf>,
    /// Client-only identifiers (hooks, browser globals) used directly in this file's body,
    /// with their source span for error reporting.
    pub client_only_usages: Vec<(oxc_span::Span, String)>,
}

/// A single reported problem, ready to print.
#[derive(Debug)]
pub struct Finding {
    pub file: PathBuf,
    pub line: usize,
    pub column: usize,
    pub severity: Severity,
    pub rule: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    #[allow(dead_code)] // reserved for lower-confidence rules added later
    Warning,
}
