use glob::Pattern;
use rayon::ThreadPoolBuilder;
use regex::bytes::{Regex, RegexBuilder};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process;
use std::time::Instant;

mod args;
mod result;
mod search;

use args::Args;
use search::{grep_rayon_directory, grep_rayon_file, grep_stdin, SearchContext};

fn build_regex(args: &Args) -> Regex {
    let mut pattern = if args.fixed_strings {
        regex::escape(&args.regex)
    } else {
        args.regex.clone()
    };

    if args.word_regexp {
        pattern = format!(r"\b(?:{})\b", pattern);
    }

    if args.line_regexp {
        pattern = format!(r"^(?:{})$", pattern);
    }

    let mut builder = RegexBuilder::new(&pattern);
    builder.case_insensitive(args.ignore_case);
    builder.build().expect("Regex pattern is invalid")
}

fn build_patterns(list: &[String]) -> Vec<Pattern> {
    list.iter()
        .map(|p| Pattern::new(p).expect("Invalid glob pattern"))
        .collect()
}

fn main() {
    let args = Args::parse();
    let start_time = Instant::now();

    let regex = build_regex(&args);

    let read_from_stdin = args.paths.is_empty();

    // Get the paths that we should search
    let paths: Vec<PathBuf> = if read_from_stdin {
        Vec::new()
    } else {
        // Take all paths from the command line arguments, and map the paths to create PathBufs
        args.paths.iter().map(PathBuf::from).collect()
    };

    let include_patterns = build_patterns(&args.include);
    let exclude_patterns = build_patterns(&args.exclude);

    let multiple_paths = !read_from_stdin && (paths.len() > 1 || args.recursive);
    let show_filename = args.with_filename || (!args.no_filename && multiple_paths);

    let is_tty = std::io::stdout().is_terminal();
    let color_enabled = match args.color.as_deref() {
        Some("always") => true,
        Some("never") => false,
        Some("auto") | None => is_tty,
        _ => is_tty,
    };

    let ctx = SearchContext {
        regex: &regex,
        args: &args,
        includes: &include_patterns,
        excludes: &exclude_patterns,
        show_filename,
        color_enabled,
    };

    let thread_pool = if args.no_parallel {
        None
    } else if let Some(jobs) = args.jobs {
        Some(
            ThreadPoolBuilder::new()
                .num_threads(jobs)
                .build()
                .expect("Failed to build thread pool"),
        )
    } else {
        None
    };

    // Match args to determine the function and collect results
    let result = if read_from_stdin {
        grep_stdin(&ctx)
    } else if args.recursive {
        grep_rayon_directory(paths, &ctx, thread_pool)
    } else {
        grep_rayon_file(paths, &ctx, thread_pool)
    };

    let exit_code = if result.errors {
        2
    } else if result.matches > 0 {
        0
    } else {
        1
    };

    if args.stats {
        let elapsed = start_time.elapsed();
        println!(
            "files scanned: {}, lines processed: {}, matches: {}, time: {:.2?}",
            result.files, result.lines, result.matches, elapsed
        );
    }

    process::exit(exit_code as i32);
}
