//! Writes the edits of a plan with a backup of every file it touches, so the whole plan can be
//! rolled back.

use std::path::{Path, PathBuf};

use super::fixer::{edits_for, FixContext};
use super::plan::FixPlan;
use crate::file_edit::FileEdit;
use crate::project::Project;

struct Backup {
    path: PathBuf,
    /// `None` when the file did not exist.
    before: Option<String>,
}

#[derive(Default)]
pub struct Transaction {
    backups: Vec<Backup>,
}

impl Transaction {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies the steps of a plan in order; each step sees the files the previous one wrote.
    pub fn apply(&mut self, plan: &FixPlan, ctx: &FixContext) -> Result<(), String> {
        for step in plan.steps() {
            let edits: Vec<FileEdit> = edits_for(step, ctx)?
                .into_iter()
                .filter(FileEdit::changes_something)
                .collect();
            if edits.is_empty() {
                return Err("The fix found nothing to change".into());
            }
            self.write(&edits)?;
        }
        Ok(())
    }

    fn write(&mut self, edits: &[FileEdit]) -> Result<(), String> {
        for e in edits {
            if !self.backups.iter().any(|b| b.path == e.path) {
                self.backups.push(Backup {
                    path: e.path.clone(),
                    before: std::fs::read_to_string(&e.path).ok(),
                });
            }
            std::fs::create_dir_all(e.path.parent().unwrap_or(&e.path))
                .map_err(|err| err.to_string())?;
            std::fs::write(&e.path, &e.after)
                .map_err(|err| format!("Cannot write {}: {err}", e.path.display()))?;
        }
        Ok(())
    }

    pub fn touched(&self) -> Vec<&Path> {
        self.backups.iter().map(|b| b.path.as_path()).collect()
    }

    /// What the transaction changed, as one diff.
    pub fn diff(&self, project: &Project) -> String {
        self.backups
            .iter()
            .map(|b| FileEdit {
                path: b.path.clone(),
                before: b.before.clone(),
                after: std::fs::read_to_string(&b.path).unwrap_or_default(),
            })
            .map(|e| e.diff(project))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Puts every touched file back as it was, and removes the files it created.
    pub fn rollback(self) {
        for b in self.backups.iter().rev() {
            match &b.before {
                Some(text) => {
                    let _ = std::fs::write(&b.path, text);
                }
                None => {
                    let _ = std::fs::remove_file(&b.path);
                }
            }
        }
    }
}
