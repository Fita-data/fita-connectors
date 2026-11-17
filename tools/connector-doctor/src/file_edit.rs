//! A change to one whole file: its old contents and its new contents.

use std::path::PathBuf;

use similar::TextDiff;

use crate::project::Project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEdit {
    pub path: PathBuf,
    /// `None` when the file is created.
    pub before: Option<String>,
    pub after: String,
}

impl FileEdit {
    /// Reads the current contents of `path`, if any, and pairs them with `after`.
    pub fn replacing(path: PathBuf, after: String) -> Self {
        Self {
            before: std::fs::read_to_string(&path).ok(),
            path,
            after,
        }
    }

    pub fn changes_something(&self) -> bool {
        self.before.as_deref() != Some(self.after.as_str())
    }

    /// A unified diff with paths relative to the workspace.
    pub fn diff(&self, project: &Project) -> String {
        let name = project.relative(&self.path).display().to_string();
        let before = self.before.clone().unwrap_or_default();
        let old = if self.before.is_some() {
            format!("a/{name}")
        } else {
            "/dev/null".into()
        };
        TextDiff::from_lines(&before, &self.after)
            .unified_diff()
            .context_radius(3)
            .header(&old, &format!("b/{name}"))
            .to_string()
    }
}
