//! rsc-boundary — static analyzer for the Next.js App Router server/client boundary.
//!
//! Finds the single most common class of bug in App Router codebases: code that assumes it's
//! running on the client (React hooks, browser globals, or code deliberately marked
//! `server-only`) ending up on the wrong side of the Server/Client Component split — something
//! that otherwise only surfaces as a confusing build error or a runtime crash.
//!
//! Pipeline:
//!   1. `scan`      — walk the directory, find every .js/.jsx/.ts/.tsx file.
//!   2. `extract`   — parse each file with oxc, pull out the facts every rule needs.
//!   3. `graph`     — assemble per-file facts into a project-wide import graph.
//!   4. `rules`     — run every boundary rule against the graph, collect findings.
//!   5. `main`      — print results, exit non-zero if anything was found (CI-friendly).

mod extract;
mod graph;
mod model;
mod resolver;
mod rules;
mod scan;
mod source_pos;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::Result;
use clap::Parser as ClapParser;
use colored::Colorize;
use rayon::prelude::*;

use model::Severity;
use resolver::PathAliases;

#[derive(ClapParser, Debug)]
#[command(
    name = "rsc-boundary",
    version,
    about = "Finds Next.js App Router server/client boundary mistakes before the build does",
    long_about = "Scans a Next.js project (typically the app/ directory) for the most common \
                  Server/Client Component mistakes: React hooks or browser globals used in a \
                  Server Component, and Client Components that transitively import \
                  'server-only' code. Works on .js, .jsx, .ts and .tsx files."
)]
struct Cli {
    /// Directory to scan (typically your `app/` folder, or project root).
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Print every scanned file, even ones with no issues (useful for sanity-checking scope).
    #[arg(long)]
    verbose: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let project_root = cli.path.canonicalize().unwrap_or_else(|_| cli.path.clone());
    let aliases = PathAliases::load(&project_root);

    let files = scan::collect_source_files(&cli.path)?;
    if files.is_empty() {
        println!(
            "{} no .js/.jsx/.ts/.tsx files found under {}",
            "warning:".yellow().bold(),
            cli.path.display()
        );
        return Ok(());
    }

    if cli.verbose {
        println!("Scanning {} files under {}...\n", files.len(), cli.path.display());
    }

    // Parse every file in parallel — this is the one step that benefits the most from Rust:
    // oxc's parser plus rayon means a few thousand files finish in well under a second.
    let facts_results: Vec<_> = files
        .par_iter()
        .map(|path| (path.clone(), extract::extract_facts(path, &aliases)))
        .collect();

    let mut facts = Vec::new();
    let mut sources = HashMap::new();
    let parse_errors = Mutex::new(Vec::new());

    for (path, result) in facts_results {
        match result {
            Ok(f) => {
                // Re-read source text for line/column reporting. Cheap relative to parsing,
                // and keeps `FileFacts` itself free of a borrowed-string lifetime.
                if let Ok(text) = std::fs::read_to_string(&path) {
                    sources.insert(path.clone(), text);
                }
                facts.push(f);
            }
            Err(e) => parse_errors.lock().unwrap().push((path, e)),
        }
    }

    for (path, err) in parse_errors.into_inner().unwrap() {
        eprintln!("{} {}: {err}", "error:".red().bold(), path.display());
    }

    let graph = graph::ImportGraph::build(facts);
    let mut findings = rules::run_all_rules(&graph, &sources);
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));

    if findings.is_empty() {
        println!(
            "{} scanned {} files, no boundary issues found",
            "✓".green().bold(),
            files.len()
        );
        return Ok(());
    }

    for f in &findings {
        let (tag, tag_colored) = match f.severity {
            Severity::Error => ("error", "error:".red().bold()),
            Severity::Warning => ("warning", "warning:".yellow().bold()),
        };
        let _ = tag;
        println!(
            "{}:{}:{}: {} {} {}",
            source_pos::display_path(&f.file).display().to_string().cyan(),
            f.line,
            f.column,
            tag_colored,
            f.message,
            format!("[{}]", f.rule).dimmed()
        );
    }

    let error_count = findings.iter().filter(|f| f.severity == Severity::Error).count();
    let warning_count = findings.len() - error_count;

    println!(
        "\n{} {} error(s), {} warning(s) across {} files",
        "✗".red().bold(),
        error_count,
        warning_count,
        files.len()
    );

    std::process::exit(1);
}
