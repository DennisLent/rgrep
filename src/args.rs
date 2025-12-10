use argparse::{ArgumentParser, Collect, List, Store, StoreTrue};

#[derive(Debug)]
pub struct Args {
    // The regex pattern provided
    pub regex: String,

    // The paths to be searched
    pub paths: Vec<String>,

    // Determine if it will be a search in a directory or a file
    pub recursive: bool,

    // Search case-insensitive
    pub ignore_case: bool,

    // Treat the pattern as a literal string instead of regex
    pub fixed_strings: bool,

    // Match only whole words
    pub word_regexp: bool,

    // Match only whole lines
    pub line_regexp: bool,

    // Only print filenames
    pub filename_only: bool,

    // Print lines and line numbers
    pub linenumbers: bool,

    // Print only the count of matching lines
    pub linecount: bool,

    // Print lines that are not matching
    pub inverse: bool,

    // Do not print matches
    pub quiet: bool,

    // Always show filename prefix
    pub with_filename: bool,

    // Never show filename prefix
    pub no_filename: bool,

    // Only search files matching the glob
    pub include: Vec<String>,

    // Skip files matching the glob
    pub exclude: Vec<String>,

    // Include hidden files/directories
    pub hidden: bool,

    // How many lines to print after the match
    pub after_context: Option<usize>,

    // How many lines to print before the match
    pub before_context: Option<usize>,

    // How many lines to print before and after the match
    pub context: Option<usize>,

    // Number of worker threads to use
    pub jobs: Option<usize>,

    // Force single-threaded mode
    pub no_parallel: bool,

    // Print performance statistics
    pub stats: bool,

    // Colorized output mode
    pub color: Option<String>,
}

impl Args {
    // Parse arguments from the command line and store them in a struct
    pub fn parse() -> Args {
        let mut args = Args {
            regex: String::new(),
            paths: Vec::new(),
            recursive: false,
            ignore_case: false,
            fixed_strings: false,
            word_regexp: false,
            line_regexp: false,
            filename_only: false,
            linenumbers: false,
            linecount: false,
            inverse: false,
            quiet: false,
            with_filename: false,
            no_filename: false,
            include: Vec::new(),
            exclude: Vec::new(),
            hidden: false,
            after_context: None,
            before_context: None,
            context: None,
            jobs: None,
            no_parallel: false,
            stats: false,
            color: None,
        };

        let mut after_lines: usize = 0;
        let mut before_lines: usize = 0;
        let mut context_lines: usize = 0;
        let mut jobs: usize = 0;
        let mut color_value = String::new();

        {
            let mut parser = ArgumentParser::new();
            parser.set_description("===== A simple grep tool built using Rust =====");

            parser
                .refer(&mut args.regex)
                .add_argument("regexPattern", Store, "Regex pattern to search for")
                .required();

            parser
                .refer(&mut args.paths)
                .add_argument("path", List, "Path to file or directory");

            parser
                .refer(&mut args.recursive)
                .add_option(&["-r", "--recursive"], StoreTrue, "Search a directory");

            parser.refer(&mut args.ignore_case).add_option(
                &["-i", "--ignore-case"],
                StoreTrue,
                "Case-insensitive matching",
            );

            parser.refer(&mut args.fixed_strings).add_option(
                &["-F", "--fixed-strings"],
                StoreTrue,
                "Treat pattern as a literal string",
            );

            parser.refer(&mut args.word_regexp).add_option(
                &["-w", "--word-regexp"],
                StoreTrue,
                "Match only whole words",
            );

            parser.refer(&mut args.line_regexp).add_option(
                &["-x", "--line-regexp"],
                StoreTrue,
                "Match only whole lines",
            );

            parser.refer(&mut args.filename_only).add_option(
                &["-l", "--files-with-matches"],
                StoreTrue,
                "Print filenames only",
            );

            parser.refer(&mut args.linenumbers).add_option(
                &["-n", "--line-number"],
                StoreTrue,
                "Print lines with match and linenumbers",
            );

            parser.refer(&mut args.linecount).add_option(
                &["-c", "--count"],
                StoreTrue,
                "Print count of lines with matching criteria",
            );

            parser.refer(&mut args.inverse).add_option(
                &["-v", "--invert-match"],
                StoreTrue,
                "Print lines with no match match (inverse search)",
            );

            parser.refer(&mut args.quiet).add_option(
                &["-q", "--quiet", "--silent"],
                StoreTrue,
                "Do not print matches, exit with status",
            );

            parser.refer(&mut args.with_filename).add_option(
                &["--with-filename"],
                StoreTrue,
                "Always show filename prefix",
            );

            parser.refer(&mut args.no_filename).add_option(
                &["--no-filename"],
                StoreTrue,
                "Never show filename prefix",
            );

            parser
                .refer(&mut args.include)
                .add_option(&["--include"], Collect, "Only search files matching glob");

            parser
                .refer(&mut args.exclude)
                .add_option(&["--exclude"], Collect, "Skip files matching glob");

            parser
                .refer(&mut args.hidden)
                .add_option(&["--hidden"], StoreTrue, "Include hidden files/directories");

            parser
                .refer(&mut after_lines)
                .add_option(&["-A", "--after-context"], Store, "Print n lines after the match");

            parser
                .refer(&mut before_lines)
                .add_option(&["-B", "--before-context"], Store, "Print n lines before the match");

            parser
                .refer(&mut context_lines)
                .add_option(&["-C", "--context"], Store, "Print n lines before and after the match");

            parser
                .refer(&mut jobs)
                .add_option(&["-j", "--jobs"], Store, "Number of worker threads to use");

            parser
                .refer(&mut args.no_parallel)
                .add_option(&["--no-parallel"], StoreTrue, "Force single-threaded mode");

            parser
                .refer(&mut args.stats)
                .add_option(&["--stats"], StoreTrue, "Print performance statistics");

            parser
                .refer(&mut color_value)
                .add_option(&["--color"], Store, "Colorize matching text (auto|always|never)");

            parser.parse_args_or_exit();
        }

        args.after_context = if after_lines > 0 { Some(after_lines) } else { None };
        args.before_context = if before_lines > 0 { Some(before_lines) } else { None };
        args.context = if context_lines > 0 { Some(context_lines) } else { None };
        args.jobs = if jobs > 0 { Some(jobs) } else { None };
        args.color = if color_value.is_empty() {
            None
        } else {
            Some(color_value)
        };

        args
    }
}
