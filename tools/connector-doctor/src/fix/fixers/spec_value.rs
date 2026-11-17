//! Sets a key on an object of the connector spec, wherever the spec is written.

use serde_json::Value;

use crate::file_edit::FileEdit;
use crate::fix::fixer::{FixContext, Fixer};
use crate::spec_source;

pub struct SpecValueFixer<'a> {
    pub pointer: &'a str,
    pub key: &'a str,
    pub value: &'a Value,
}

impl Fixer for SpecValueFixer<'_> {
    fn edits(&self, ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
        let spec = ctx
            .spec
            .ok_or("The connector emitted no spec, so the spec source cannot be found")?;
        Ok(vec![spec_source::set(
            ctx.project,
            spec,
            self.pointer,
            self.key,
            self.value,
        )?])
    }
}
