//! Every boundary rule the tool knows about, run against the project-wide `ImportGraph`.
//!
//! Each rule is intentionally narrow and explainable: it should be obvious from the message
//! alone what broke and how to fix it, because the person reading it may not know Next.js's
//! Server/Client Component model in depth.

use crate::graph::ImportGraph;
use crate::model::{ComponentKind, Finding, Severity};
use crate::source_pos::line_col;

pub fn run_all_rules(graph: &ImportGraph, sources: &std::collections::HashMap<std::path::PathBuf, String>) -> Vec<Finding> {
    let mut findings = Vec::new();

    for facts in graph.all_files() {
        let Some(source_text) = sources.get(&facts.path) else { continue };

        // Rule A: Server Component using client-only APIs (hooks, browser globals).
        // A Client Component is explicitly allowed to use these, so it's skipped.
        if facts.kind == ComponentKind::Server {
            for (span, name) in &facts.client_only_usages {
                let (line, column) = line_col(source_text, span.start);
                findings.push(Finding {
                    file: facts.path.clone(),
                    line,
                    column,
                    severity: Severity::Error,
                    rule: "server-uses-client-api",
                    message: format!(
                        "`{name}` used in a Server Component (no \"use client\" directive) — \
                         this will fail at runtime. Add \"use client\" at the top of the file, \
                         or move this logic into a separate Client Component."
                    ),
                });
            }
        }

        // Rule C: anything reachable from a Client Component that transitively imports a
        // `server-only`-marked module. This is a build-time error in real Next.js projects,
        // but the generic bundler message doesn't show *which* import chain caused it.
        if facts.kind == ComponentKind::Client
            && let Some(chain) = graph.find_server_only_chain(&facts.path)
                && chain.len() > 1 {
                    let chain_str = chain
                        .iter()
                        .map(|p| crate::source_pos::display_path(p).display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n    imports -> ");
                    findings.push(Finding {
                        file: facts.path.clone(),
                        line: 1,
                        column: 1,
                        severity: Severity::Error,
                        rule: "client-imports-server-only",
                        message: format!(
                            "this Client Component transitively imports a module marked \
                             \"server-only\" — this will fail the build. Import chain:\n    {chain_str}"
                        ),
                    });
                }
    }

    findings
}
