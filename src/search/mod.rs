use glob::Pattern;
use regex::bytes::Regex;

use crate::args::Args;

pub mod directory;
pub mod file;

pub use directory::grep_rayon_directory;
pub use file::{grep_rayon_file, grep_stdin};

#[derive(Debug, Default, Clone, Copy)]
pub struct SearchResult {
    pub matches: usize,
    pub errors: bool,
    pub files: usize,
    pub lines: usize,
}

impl SearchResult {
    pub fn combine(&mut self, other: SearchResult) {
        self.matches += other.matches;
        self.errors |= other.errors;
        self.files += other.files;
        self.lines += other.lines;
    }
}

pub struct SearchContext<'a> {
    pub regex: &'a Regex,
    pub args: &'a Args,
    pub includes: &'a [Pattern],
    pub excludes: &'a [Pattern],
    pub show_filename: bool,
    pub color_enabled: bool,
}
