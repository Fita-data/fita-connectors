//! Adds a crate to `members` in the workspace Cargo.toml.

use crate::file_edit::FileEdit;
use crate::fix::fixer::{FixContext, Fixer};
use crate::project::read_toml;

pub struct WorkspaceMemberFixer<'a> {
    pub member: &'a str,
}

impl Fixer for WorkspaceMemberFixer<'_> {
    fn edits(&self, ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
        let path = ctx.project.workspace_root.join("Cargo.toml");
        let before = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut doc = read_toml(&path)?;
        let members = doc["workspace"]["members"]
            .as_array_mut()
            .ok_or("The workspace Cargo.toml has no members array")?;
        if !members.iter().any(|m| m.as_str() == Some(self.member)) {
            members.push(self.member);
        }
        Ok(vec![FileEdit {
            path,
            before: Some(before),
            after: doc.to_string(),
        }])
    }
}
