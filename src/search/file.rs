use glob::Pattern;
use rayon::prelude::*;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use super::{SearchContext, SearchResult};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

// Helper to read all lines from any buffered reader (avoids UTF-8 requirements)
fn read_lines_from_reader<R: BufRead>(mut reader: R) -> io::Result<Vec<Vec<u8>>> {
    let mut lines = Vec::new();
    loop {
        let mut buf = Vec::new();
        let bytes = reader.read_until(b'\n', &mut buf)?;
        if bytes == 0 {
            break;
        }
        if buf.ends_with(&[b'\n']) {
            buf.pop();
            if buf.ends_with(&[b'\r']) {
                buf.pop();
            }
        }
        lines.push(buf);
    }
    Ok(lines)
}

fn read_file_lines(file_path: &Path) -> io::Result<Vec<Vec<u8>>> {
    let file = fs::File::open(file_path)?;
    let reader = io::BufReader::new(file);
    read_lines_from_reader(reader)
}

fn read_stdin_lines() -> io::Result<Vec<Vec<u8>>> {
    let stdin = io::stdin();
    let reader = stdin.lock();
    read_lines_from_reader(reader)
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|name| name.starts_with('.'))
        .unwrap_or(false)
}

fn matches_patterns(path: &Path, patterns: &[Pattern]) -> bool {
    patterns.iter().any(|pat| pat.matches_path(path))
}

fn should_skip(path: &Path, ctx: &SearchContext<'_>) -> bool {
    if !ctx.args.hidden && is_hidden(path) {
        return true;
    }

    if !ctx.args.include.is_empty() && !matches_patterns(path, ctx.includes) {
        return true;
    }

    if !ctx.excludes.is_empty() && matches_patterns(path, ctx.excludes) {
        return true;
    }

    false
}

fn print_line(path: &Path, show_filename: bool, show_numbers: bool, line_no: usize, line: &str) {
    let mut prefix = String::new();
    if show_filename {
        prefix.push_str(&format!("{}:", path.display()));
    }
    if show_numbers {
        prefix.push_str(&format!("{}:", line_no));
    }
    println!("{}{}", prefix, line);
}

fn render_line(line: &[u8], ctx: &SearchContext<'_>, highlight: bool) -> String {
    if !highlight || !ctx.color_enabled {
        return String::from_utf8_lossy(line).into_owned();
    }

    let mut rendered = Vec::with_capacity(line.len());
    let mut last = 0;
    for m in ctx.regex.find_iter(line) {
        rendered.extend_from_slice(&line[last..m.start()]);
        rendered.extend_from_slice(b"\x1b[31m");
        rendered.extend_from_slice(&line[m.start()..m.end()]);
        rendered.extend_from_slice(b"\x1b[0m");
        last = m.end();
    }
    rendered.extend_from_slice(&line[last..]);
    String::from_utf8_lossy(&rendered).into_owned()
}

fn search_lines(path: &Path, lines: Vec<Vec<u8>>, ctx: &SearchContext<'_>) -> SearchResult {
    let before = ctx
        .args
        .before_context
        .or(ctx.args.context)
        .unwrap_or(0);
    let after = ctx.args.after_context.or(ctx.args.context).unwrap_or(0);

    let mut match_count = 0usize;
    let mut printed_filename_only = false;

    let mut result = SearchResult {
        matches: 0,
        errors: false,
        files: 1,
        lines: lines.len(),
    };

    for (idx, line) in lines.iter().enumerate() {
        let is_match = ctx.regex.is_match(line);
        let selected = if ctx.args.inverse { !is_match } else { is_match };
        if !selected {
            continue;
        }

        match_count += 1;

        if ctx.args.quiet {
            result.matches = match_count;
            return result;
        }

        if ctx.args.filename_only {
            if !printed_filename_only {
                println!("{}", path.display());
                printed_filename_only = true;
            }
            continue;
        }

        if ctx.args.linecount {
            continue;
        }

        let start = idx.saturating_sub(before);
        let end = usize::min(lines.len(), idx + after + 1);

        for line_idx in start..end {
            let is_highlight_line = !ctx.args.inverse && line_idx == idx;
            let line_text = render_line(&lines[line_idx], ctx, is_highlight_line);
            print_line(path, ctx.show_filename, ctx.args.linenumbers, line_idx + 1, &line_text);
        }
    }

    if ctx.args.linecount && !ctx.args.quiet {
        if ctx.show_filename {
            println!("{}:{}", path.display(), match_count);
        } else {
            println!("{}", match_count);
        }
    }

    result.matches = match_count;
    result
}

// Search a single file
pub fn search_file(path: &Path, ctx: &SearchContext<'_>) -> SearchResult {
    if should_skip(path, ctx) {
        return SearchResult::default();
    }

    let lines = match read_file_lines(path) {
        Ok(lines) => lines,
        Err(err) => {
            eprintln!("Failed to read {:?}: {}", path, err);
            return SearchResult {
                matches: 0,
                errors: true,
                files: 0,
                lines: 0,
            };
        }
    };

    search_lines(path, lines, ctx)
}

// Search standard input
pub fn grep_stdin(ctx: &SearchContext<'_>) -> SearchResult {
    let lines = match read_stdin_lines() {
        Ok(lines) => lines,
        Err(err) => {
            eprintln!("Failed to read from stdin: {}", err);
            return SearchResult {
                matches: 0,
                errors: true,
                files: 0,
                lines: 0,
            };
        }
    };

    let stdin_path = Path::new("stdin");
    search_lines(stdin_path, lines, ctx)
}

pub fn grep_rayon_file(
    pathvec: Vec<PathBuf>,
    ctx: &SearchContext<'_>,
    thread_pool: Option<rayon::ThreadPool>,
) -> SearchResult {
    if ctx.args.no_parallel {
        let mut result = SearchResult::default();
        for path in pathvec {
            if !path.is_dir() {
                result.combine(search_file(&path, ctx));
            } else {
                eprintln!("{:?} is a directory. Please use recursive search -r", path);
            }
        }
        return result;
    }

    let matches = AtomicUsize::new(0);
    let errors = AtomicBool::new(false);
    let files = AtomicUsize::new(0);
    let lines = AtomicUsize::new(0);

    let run = || {
        pathvec.par_iter().for_each(|path| {
            if !path.is_dir() {
                let res = search_file(path, ctx);
                matches.fetch_add(res.matches, Ordering::Relaxed);
                if res.errors {
                    errors.store(true, Ordering::Relaxed);
                }
                files.fetch_add(res.files, Ordering::Relaxed);
                lines.fetch_add(res.lines, Ordering::Relaxed);
            } else {
                eprintln!("{:?} is a directory. Please use recursive search -r", path);
            }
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
