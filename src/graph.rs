//! Project-wide import graph, built from every file's `FileFacts`. This is what lets rules
//! reason across files — e.g. "does this Server Component transitively import a module that
//! is marked `server-only`, through a chain that a Client Component also imports?"

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::model::FileFacts;

pub struct ImportGraph {
    facts_by_path: HashMap<PathBuf, FileFacts>,
}

impl ImportGraph {
    pub fn build(facts: Vec<FileFacts>) -> Self {
        let facts_by_path = facts.into_iter().map(|f| (f.path.clone(), f)).collect();
        ImportGraph { facts_by_path }
    }

    #[allow(dead_code)] // part of the public API surface for future rules
    pub fn get(&self, path: &Path) -> Option<&FileFacts> {
        self.facts_by_path.get(path)
    }

    pub fn all_files(&self) -> impl Iterator<Item = &FileFacts> {
        self.facts_by_path.values()
    }

    /// Does `start` transitively import a file marked `imports_server_only`? Used to catch a
    /// Client Component (or anything reachable from one) that pulls in server-only code —
    /// which Next.js itself will refuse to build, but is much easier to fix when the exact
    /// import chain is reported, rather than reading a bundler stack trace.
    ///
    /// Returns the chain of file paths from `start` down to the offending server-only module,
    /// if one exists.
    pub fn find_server_only_chain(&self, start: &Path) -> Option<Vec<PathBuf>> {
        let mut visited = HashSet::new();
        let mut path_stack = Vec::new();
        self.dfs_for_server_only(start, &mut visited, &mut path_stack)
    }

    fn dfs_for_server_only(
        &self,
        current: &Path,
        visited: &mut HashSet<PathBuf>,
        path_stack: &mut Vec<PathBuf>,
    ) -> Option<Vec<PathBuf>> {
        if !visited.insert(current.to_path_buf()) {
            return None;
        }
        path_stack.push(current.to_path_buf());

        let Some(facts) = self.facts_by_path.get(current) else {
            path_stack.pop();
            return None;
        };

        if facts.imports_server_only {
            return Some(path_stack.clone());
        }

        for import in &facts.local_imports {
            if let Some(chain) = self.dfs_for_server_only(import, visited, path_stack) {
                return Some(chain);
            }
        }

        path_stack.pop();
        None
    }
}
