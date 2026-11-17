//! Renames the JSON key a field serializes to, with `#[serde(rename = "...")]`, and updates test
//! code that asserts the old key.

use std::path::PathBuf;

use crate::file_edit::FileEdit;
use crate::fix::fixer::{FixContext, Fixer};
use crate::rust::model::{FieldInfo, RustModel};
use crate::rust::source::{ParsedFiles, SourceFile};
use crate::rust::test_code::rename_json_key;
use crate::rust::text_edit::{apply_edits, TextEdit};

pub struct SerdeRenameFixer<'a> {
    pub wrong: &'a str,
    pub right: &'a str,
}

impl Fixer for SerdeRenameFixer<'_> {
    fn edits(&self, ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
        rename_key(&ctx.project.rust_files(), self.wrong, self.right)
    }
}

/// The one non-test field among `files` that serializes to `wrong`.
fn the_field(parsed: &ParsedFiles, wrong: &str) -> Result<FieldInfo, String> {
    let candidates: Vec<FieldInfo> = parsed
        .files
        .iter()
        .flat_map(|(file, ast)| RustModel::of(file, ast).fields)
        .filter(|f| !f.in_test && f.serialized == wrong)
        .collect();
    match candidates.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(format!(
            "No Rust field serializes to `{wrong}` in the connector or its workspace dependencies{}",
            parsed.skipped_note()
        )),
        many => Err(format!(
            "Several Rust fields serialize to `{wrong}`: {}. Choose which one to rename",
            many.iter()
                .map(|f| format!("{}.{} ({}:{})", f.owner, f.ident, f.file.display(), f.line))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The edit on the field: replace its existing rename, or add one before it.
fn rename_edit(file: &SourceFile, field: &FieldInfo, right: &str) -> TextEdit {
    match field.rename_lit {
        Some(span) => TextEdit::replace(
            file.offset(span.start()),
            file.offset(span.end()),
            format!("\"{right}\""),
        ),
        None => TextEdit::insert(
            file.offset(field.insert_at),
            format!(
                "#[serde(rename = \"{right}\")]\n{}",
                file.indent_of_line(field.insert_at.line)
            ),
        ),
    }
}

/// Renames the key `wrong` to `right` on the one field that produces it, and in test code.
pub fn rename_key(files: &[PathBuf], wrong: &str, right: &str) -> Result<Vec<FileEdit>, String> {
    let parsed = ParsedFiles::load(files);
    let field = the_field(&parsed, wrong)?;
    let mut out = Vec::new();
    for (file, ast) in &parsed.files {
        let mut edits = rename_json_key(file, ast, wrong, right)?;
        if file.path == field.file {
            edits.push(rename_edit(file, &field, right));
        }
        if !edits.is_empty() {
            out.push(FileEdit {
                path: file.path.clone(),
                before: Some(file.text.clone()),
                after: apply_edits(&file.text, edits)?,
            });
        }
    }
    Ok(out)
}
