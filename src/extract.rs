//! Parses a single file with oxc and extracts the `FileFacts` every rule needs: component
//! kind, client-only API usage, `server-only` imports, and the list of local modules it
//! imports (for the project-wide import graph built in `graph.rs`).

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, Expression, ImportDeclarationSpecifier, Program};
use oxc_ast_visit::Visit;
use oxc_parser::Parser as OxcParser;
use oxc_span::{SourceType, Span};

use crate::model::{ComponentKind, FileFacts};
use crate::resolver::{self, PathAliases};

/// Hook names that only work inside a Client Component. Not exhaustive, but covers every
/// hook that ships in `react` and `react-dom` as of React 19 plus the common "the component
/// clearly needs interactivity" signals.
const CLIENT_ONLY_HOOKS: &[&str] = &[
    "useState",
    "useEffect",
    "useLayoutEffect",
    "useRef",
    "useContext",
    "useReducer",
    "useCallback",
    "useMemo",
    "useImperativeHandle",
    "useSyncExternalStore",
    "useTransition",
    "useDeferredValue",
    "useInsertionEffect",
    "useOptimistic",
    "useFormStatus",
];

/// Browser-only globals that have no meaning during server rendering.
const BROWSER_GLOBALS: &[&str] = &["window", "document", "localStorage", "sessionStorage", "navigator"];

pub fn extract_facts(path: &Path, aliases: &PathAliases) -> Result<FileFacts> {
    let source_text =
        fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;

    // The parser mode (TS syntax on/off, JSX on/off) is derived from the file extension, but
    // `SourceType::from_path` only turns JSX on for `.jsx`/`.tsx`. Next.js lets plain `.js`
    // files contain JSX too, so JSX parsing is forced on unconditionally — a no-op for files
    // that don't use any JSX syntax.
    let source_type = SourceType::from_path(path)
        .unwrap_or_else(|_| SourceType::default())
        .with_jsx(true);

    let allocator = Allocator::default();
    let ret = OxcParser::new(&allocator, &source_text, source_type).parse();

    if ret.program.body.is_empty() && !ret.diagnostics.is_empty() {
        anyhow::bail!(
            "could not parse: {}",
            ret.diagnostics.first().map(|e| e.to_string()).unwrap_or_default()
        );
    }

    let program = ret.program;
    let kind = detect_component_kind(&program);

    let mut visitor = FactsVisitor::default();
    visitor.visit_program(&program);

    let local_imports = visitor
        .import_sources
        .iter()
        .filter_map(|spec| resolver::resolve_import(path, spec, aliases))
        .collect();

    Ok(FileFacts {
        path: path.to_path_buf(),
        kind,
        imports_server_only: visitor.imports_server_only,
        local_imports,
        client_only_usages: visitor.client_only_usages,
    })
}

/// A file is a Client Component iff it carries the `'use client'` directive prologue — exactly
/// what Next.js itself checks for. oxc parses directive-prologue entries (`"use client"`,
/// `"use strict"`, etc.) into `Program::directives`, separately from `Program::body`.
fn detect_component_kind(program: &Program) -> ComponentKind {
    let is_client = program
        .directives
        .iter()
        .any(|d| d.directive.as_str() == "use client");

    if is_client {
        ComponentKind::Client
    } else {
        ComponentKind::Server
    }
}

#[derive(Default)]
struct FactsVisitor<'a> {
    client_only_usages: Vec<(Span, String)>,
    imports_server_only: bool,
    import_sources: Vec<&'a str>,
}

impl<'a> Visit<'a> for FactsVisitor<'a> {
    fn visit_import_declaration(&mut self, decl: &oxc_ast::ast::ImportDeclaration<'a>) {
        let source = decl.source.value.as_str().unwrap_or_default();
        if source == "server-only" {
            self.imports_server_only = true;
        }
        self.import_sources.push(source);

        // Still walk specifiers via the default machinery in case future rules need them.
        if let Some(specifiers) = &decl.specifiers {
            for spec in specifiers {
                match spec {
                    ImportDeclarationSpecifier::ImportSpecifier(_)
                    | ImportDeclarationSpecifier::ImportDefaultSpecifier(_)
                    | ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {}
                }
            }
        }
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        // `require('server-only')` — some codebases still use CommonJS requires even in
        // otherwise-modern Next.js projects.
        if let Expression::Identifier(callee) = &call.callee {
            if callee.name.as_str() == "require"
                && let Some(Argument::StringLiteral(s)) = call.arguments.first()
                    && s.value.as_str() == Some("server-only") {
                        self.imports_server_only = true;
                    }

            let name = callee.name.as_str();
            if CLIENT_ONLY_HOOKS.contains(&name) {
                self.client_only_usages.push((call.span, name.to_string()));
            }
        }

        for arg in &call.arguments {
            if let Argument::SpreadElement(spread) = arg {
                self.visit_expression(&spread.argument);
            } else if let Some(expr) = arg.as_expression() {
                self.visit_expression(expr);
            }
        }
    }

    fn visit_identifier_reference(&mut self, ident: &oxc_ast::ast::IdentifierReference<'a>) {
        let name = ident.name.as_str();
        if BROWSER_GLOBALS.contains(&name) {
            self.client_only_usages.push((ident.span, name.to_string()));
        }
    }
}
