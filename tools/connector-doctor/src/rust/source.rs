//! A Rust file with its text, and the mapping from `proc_macro2` spans to byte offsets.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use proc_macro2::{LineColumn, TokenStream};

pub struct SourceFile {
    pub path: PathBuf,
    pub text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        Ok(Self::new(path.to_path_buf(), text))
    }

    pub fn new(path: PathBuf, text: String) -> Self {
        let line_starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Self {
            path,
            text,
            line_starts,
        }
    }

    /// Byte offset of a span position (1-based line, 0-based column in characters).
    pub fn offset(&self, at: LineColumn) -> usize {
        let start = self.line_start(at.line);
        self.text[start..]
            .char_indices()
            .nth(at.column)
            .map(|(i, _)| start + i)
            .unwrap_or(self.text.len())
    }

    /// Byte offset where a 1-based line starts, or the end of the text past the last line.
    pub fn line_start(&self, line: usize) -> usize {
        self.line_starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(self.text.len())
    }

    /// Leading whitespace of a 1-based line.
    pub fn indent_of_line(&self, line: usize) -> String {
        self.text[self.line_start(line)..]
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect()
    }

    pub fn parse(&self) -> Result<syn::File, String> {
        syn::parse_file(&self.text)
            .map_err(|e| format!("Cannot parse {}: {e}", self.path.display()))
    }

    pub fn tokens(&self) -> Result<TokenStream, String> {
        TokenStream::from_str(&self.text)
            .map_err(|e| format!("Cannot tokenize {}: {e}", self.path.display()))
    }

    /// Whether the whole file is test code: anything under a `tests/` directory.
    pub fn is_test_file(&self) -> bool {
        self.path.components().any(|c| c.as_os_str() == "tests")
    }
}

/// Files read and parsed, and why the others could not be.
pub struct ParsedFiles {
    pub files: Vec<(SourceFile, syn::File)>,
    pub skipped: Vec<String>,
}

impl ParsedFiles {
    /// Reads and parses every file. One that cannot be read or parsed is skipped, not fatal:
    /// it is not part of the build, or a later build check catches it.
    pub fn load(paths: &[PathBuf]) -> Self {
        let mut files = Vec::new();
        let mut skipped = Vec::new();
        for path in paths {
            match SourceFile::read(path).and_then(|f| f.parse().map(|ast| (f, ast))) {
                Ok(pair) => files.push(pair),
                Err(e) => skipped.push(e),
            }
        }
        Self { files, skipped }
    }

    /// `. Skipped files: ...` for error messages, or nothing.
    pub fn skipped_note(&self) -> String {
        if self.skipped.is_empty() {
            String::new()
        } else {
            format!(". Skipped files: {}", self.skipped.join("; "))
        }
    }
}
