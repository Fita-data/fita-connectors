//! Adds the values an enum is missing, compared with the official protocol enum.

use std::path::PathBuf;

use crate::file_edit::FileEdit;
use crate::fix::fixer::{FixContext, Fixer};
use crate::rust::case::pascal_ident;
use crate::rust::model::{EnumInfo, RustModel};
use crate::rust::source::{ParsedFiles, SourceFile};
use crate::rust::text_edit::{apply_edits, TextEdit};

pub struct EnumVariantsFixer<'a> {
    pub known: &'a [String],
    pub missing: &'a [String],
}

impl Fixer for EnumVariantsFixer<'_> {
    fn edits(&self, ctx: &FixContext) -> Result<Vec<FileEdit>, String> {
        add_variants(&ctx.project.rust_files(), self.known, self.missing)
    }
}

/// The one non-test unit enum that serializes to exactly `known`.
fn the_enum(parsed: &ParsedFiles, known: &[String]) -> Result<EnumInfo, String> {
    let mut found: Vec<EnumInfo> = parsed
        .files
        .iter()
        .flat_map(|(file, ast)| RustModel::of(file, ast).enums)
        .filter(|e| !e.in_test && e.unit_only && e.accepts_exactly(known))
        .collect();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!(
            "No Rust enum accepts exactly {}{}",
            known
                .iter()
                .map(|k| format!("`{k}`"))
                .collect::<Vec<_>>()
                .join(", "),
            parsed.skipped_note()
        )),
        _ => Err(format!(
            "Several Rust enums accept the same values: {}",
            found
                .iter()
                .map(|e| format!("{} ({})", e.name, e.file.display()))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The lines declaring the new variants, with a serde rename when the enum's case convention
/// would not produce the value from the identifier.
fn variant_lines(info: &EnumInfo, missing: &[String], indent: &str) -> String {
    let mut text = String::new();
    for value in missing {
        let mut ident = pascal_ident(value);
        while info.variants.iter().any(|(i, _)| *i == ident) {
            ident.push('_');
        }
        let natural = info
            .rename_all
            .map(|r| r.variant(&ident))
            .unwrap_or_else(|| ident.clone());
        if natural != *value {
            text.push_str(&format!("{indent}#[serde(rename = \"{value}\")]\n"));
        }
        text.push_str(&format!("{indent}{ident},\n"));
    }
    text
}

/// Adds `missing` values to the one enum that accepts `known`.
pub fn add_variants(
    files: &[PathBuf],
    known: &[String],
    missing: &[String],
) -> Result<Vec<FileEdit>, String> {
    let info = the_enum(&ParsedFiles::load(files), known)?;
    let file = SourceFile::read(&info.file)?;
    let mut edits = Vec::new();
    if let (false, Some(end)) = (info.trailing_comma, info.last_variant_end) {
        edits.push(TextEdit::insert(file.offset(end), ","));
    }
    let indent = info
        .first_variant_line
        .map(|l| file.indent_of_line(l))
        .unwrap_or_else(|| "    ".into());
    let lines = variant_lines(&info, missing, &indent);
    // Before the closing brace: at the start of its line when it stands alone, else inline.
    let line_start = file.line_start(info.close_brace.line);
    let brace = file.offset(info.close_brace);
    edits.push(if file.text[line_start..brace].trim().is_empty() {
        TextEdit::insert(line_start, lines)
    } else {
        TextEdit::insert(brace, format!("\n{lines}"))
    });
    Ok(vec![FileEdit {
        path: file.path.clone(),
        before: Some(file.text.clone()),
        after: apply_edits(&file.text, edits)?,
    }])
}
