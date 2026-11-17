//! A plan made of several steps, previewed one after the other (a composite fixer).
//!
//! Each step is previewed against the files as they are now. When the plan is applied,
//! [`Transaction`](crate::fix::transaction::Transaction) writes one step before computing the
//! next, so later steps see earlier ones.

use crate::file_edit::FileEdit;
use crate::fix::fixer::{fixer_for, FixContext, Fixer};
use crate::fix::plan::FixPlan;

pub struct SequenceFixer<'a> {
    pub plans: &'a [FixPlan],
}

impl Fixer for SequenceFixer<'_> {
    fn edits(&self, ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
        let mut all = Vec::new();
        for plan in self.plans {
            all.extend(fixer_for(plan).edits(ctx)?);
        }
        Ok(all)
    }
}
