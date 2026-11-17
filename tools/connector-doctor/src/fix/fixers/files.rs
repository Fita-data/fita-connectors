//! Plain file changes: writing a whole file, and replacing a piece of text.

use std::path::Path;

use crate::file_edit::FileEdit;
use crate::fix::fixer::{FixContext, Fixer};

pub struct WriteFileFixer<'a> {
    pub path: &'a Path,
    pub contents: &'a str,
}

impl Fixer for WriteFileFixer<'_> {
    fn edits(&self, _ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
        Ok(vec![FileEdit::replacing(
            self.path.to_path_buf(),
            self.contents.to_string(),
        )])
    }
}

pub struct ReplaceTextFixer<'a> {
    pub path: &'a Path,
    pub old: &'a str,
    pub new: &'a str,
}

impl Fixer for ReplaceTextFixer<'_> {
    fn edits(&self, _ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
        let before = std::fs::read_to_string(self.path)
            .map_err(|e| format!("Cannot read {}: {e}", self.path.display()))?;
        if !before.contains(self.old) {
            return Err(format!(
                "{} no longer contains the text to replace",
                self.path.display()
            ));
        }
        Ok(vec![FileEdit {
            path: self.path.to_path_buf(),
            after: before.replace(self.old, self.new),
            before: Some(before),
        }])
    }
}
