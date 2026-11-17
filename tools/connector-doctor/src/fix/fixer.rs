//! The strategies that turn a [`FixPlan`] into file edits, and the factory that picks one.
//!
//! Each kind of plan has its own [`Fixer`] in [`super::fixers`]. A fixer only computes edits
//! against the files as they are now; writing, verifying and undoing is the job of
//! [`super::transaction`] and [`super::verify`].

use serde_json::Value;

use super::fixers::{
    EnumVariantsFixer, ReplaceTextFixer, SequenceFixer, SerdeRenameFixer, SpecValueFixer,
    WorkspaceMemberFixer, WriteFileFixer,
};
use super::plan::FixPlan;
use super::rustfmt::format_rust;
use crate::file_edit::FileEdit;
use crate::project::Project;

/// What a fixer may look at.
#[derive(Clone, Copy)]
pub struct FixContext<'a> {
    pub project: &'a Project,
    /// The config schema the connector emits, for spec fixes.
    pub spec: Option<&'a Value>,
}

pub trait Fixer {
    fn edits(&self, ctx: &FixContext) -> Result<Vec<FileEdit>, String>;
}

/// The fixer for a plan.
pub fn fixer_for(plan: &FixPlan) -> Box<dyn Fixer + '_> {
    match plan {
        FixPlan::RenameSerdeKey { wrong, right, .. } => Box::new(SerdeRenameFixer { wrong, right }),
        FixPlan::AddEnumVariants { known, missing, .. } => {
            Box::new(EnumVariantsFixer { known, missing })
        }
        FixPlan::SpecSet {
            pointer,
            key,
            value,
        } => Box::new(SpecValueFixer {
            pointer,
            key,
            value,
        }),
        FixPlan::WriteFile { path, contents, .. } => Box::new(WriteFileFixer { path, contents }),
        FixPlan::Replace { path, old, new, .. } => Box::new(ReplaceTextFixer { path, old, new }),
        FixPlan::AddWorkspaceMember { member } => Box::new(WorkspaceMemberFixer { member }),
        FixPlan::Several(plans) => Box::new(SequenceFixer { plans }),
    }
}

/// The edits of a plan against the files as they are now. Rust files are formatted with
/// rustfmt, so a preview shows exactly what will be written.
pub fn edits_for(plan: &FixPlan, ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
    let mut edits = fixer_for(plan).edits(ctx)?;
    for e in edits
        .iter_mut()
        .filter(|e| e.path.extension().is_some_and(|x| x == "rs"))
    {
        e.after = format_rust(&e.after)
            .map_err(|err| format!("{}: {err}", ctx.project.relative(&e.path).display()))?;
    }
    Ok(edits)
}

/// The diff a plan would produce. Steps are previewed against the files as they are now.
pub fn preview(plan: &FixPlan, ctx: &FixContext) -> Result<String, String> {
    Ok(edits_for(plan, ctx)?
        .iter()
        .map(|e| e.diff(ctx.project))
        .collect::<Vec<_>>()
        .join("\n"))
}
