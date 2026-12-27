//! Converts byte offsets into human-readable (line, column) pairs for terminal output, and
//! shortens absolute paths back to something readable relative to the current directory.

/// 1-indexed (line, column) for a given byte offset into `source`.
pub fn line_col(source: &str, offset: u32) -> (usize, usize) {
    let offset = offset as usize;
    let mut line = 1;
    let mut col = 1;
    for (i, ch) in source.char_indices() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Displays an absolute path relative to the current working directory when possible, since
/// every path in the pipeline is canonicalized internally (see `scan.rs`) but an absolute path
/// is noisy and harder to scan in terminal output than a project-relative one.
pub fn display_path(path: &std::path::Path) -> std::path::PathBuf {
    std::env::current_dir()
        .ok()
        .and_then(|cwd| path.strip_prefix(&cwd).ok())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| path.to_path_buf())
}
