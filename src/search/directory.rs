use glob::Pattern;
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};

use super::{file::search_file, SearchContext, SearchResult};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|name| name.starts_with('.'))
        .unwrap_or(false)
}

fn matches_patterns(path: &Path, patterns: &[Pattern]) -> bool {
    patterns.iter().any(|pat| pat.matches_path(path))
}

fn should_skip_dir(path: &Path, ctx: &SearchContext<'_>) -> bool {
    if !ctx.args.hidden && is_hidden(path) {
        return true;
    }

    if !ctx.excludes.is_empty() && matches_patterns(path, ctx.excludes) {
        return true;
    }

    false
}

fn handle_entry(path: PathBuf, ctx: &SearchContext<'_>) -> SearchResult {
    if path.is_dir() {
        if should_skip_dir(&path, ctx) {
            return SearchResult::default();
        }
        search_directory(&path, ctx)
    } else {
        search_file(&path, ctx)
    }
}

// Recursive search function for directories
fn search_directory(root_path: &Path, ctx: &SearchContext<'_>) -> SearchResult {
    let entries = match fs::read_dir(root_path) {
        Ok(entries) => entries,
        Err(err) => {
            eprintln!("Failed to read directory {:?}: {}", root_path, err);
            return SearchResult {
                matches: 0,
                errors: true,
                files: 0,
                lines: 0,
            };
        }
    };

    if ctx.args.no_parallel {
        let mut result = SearchResult::default();
        for entry in entries.flatten() {
            result.combine(handle_entry(entry.path(), ctx));
        }
        return result;
    }

    let matches = AtomicUsize::new(0);
    let errors = AtomicBool::new(false);
    let files = AtomicUsize::new(0);
    let lines = AtomicUsize::new(0);

    entries
        .flatten()
        .par_bridge()
        .for_each(|entry| {
            let res = handle_entry(entry.path(), ctx);
            matches.fetch_add(res.matches, Ordering::Relaxed);
            if res.errors {
                errors.store(true, Ordering::Relaxed);
            }
            files.fetch_add(res.files, Ordering::Relaxed);
            lines.fetch_add(res.lines, Ordering::Relaxed);
        });

    SearchResult {
        matches: matches.load(Ordering::Relaxed),
        errors: errors.load(Ordering::Relaxed),
        files: files.load(Ordering::Relaxed),
        lines: lines.load(Ordering::Relaxed),
    }
}

// Overarching function for directory search in case there are multiple directories
pub fn grep_rayon_directory(
    pathvec: Vec<PathBuf>,
    ctx: &SearchContext<'_>,
    thread_pool: Option<rayon::ThreadPool>,
) -> SearchResult {
    if ctx.args.no_parallel {
        let mut result = SearchResult::default();
        for path in pathvec {
            result.combine(search_directory(&path, ctx));
        }
        return result;
    }

    let matches = AtomicUsize::new(0);
    let errors = AtomicBool::new(false);
    let files = AtomicUsize::new(0);
    let lines = AtomicUsize::new(0);

    let run = || {
        pathvec
            .par_iter()
            .for_each(|path| {
                let res = search_directory(path, ctx);
                matches.fetch_add(res.matches, Ordering::Relaxed);
                if res.errors {
                    errors.store(true, Ordering::Relaxed);
                }
                files.fetch_add(res.files, Ordering::Relaxed);
                lines.fetch_add(res.lines, Ordering::Relaxed);
            });
    };

    if let Some(pool) = thread_pool {
        pool.install(run);
    } else {
        run();
    }

    SearchResult {
        matches: matches.load(Ordering::Relaxed),
        errors: errors.load(Ordering::Relaxed),
        files: files.load(Ordering::Relaxed),
        lines: lines.load(Ordering::Relaxed),
    }
}
