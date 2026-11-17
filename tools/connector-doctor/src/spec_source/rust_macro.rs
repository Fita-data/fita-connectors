//! A spec written as a `json!` block in the connector's Rust code.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::json_macro::{json_macros, JNode};
use super::SpecSource;
use crate::file_edit::FileEdit;
use crate::project::Project;
use crate::rust::source::SourceFile;
use crate::rust::text_edit::apply_edits;

pub struct MacroSpec {
    file: PathBuf,
    root: JNode,
}

fn property_keys(v: &Value) -> Vec<String> {
    let mut keys: Vec<String> = v
        .get("properties")
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

impl MacroSpec {
    /// The `json!` block whose properties match the spec, preferring one with the same title.
    pub fn find(project: &Project, spec: &Value) -> Option<Self> {
        let wanted = property_keys(spec);
        if wanted.is_empty() {
            return None;
        }
        let candidates = project
            .connector_rust_files()
            .into_iter()
            .filter_map(|path| SourceFile::read(&path).ok())
            .flat_map(|file| {
                json_macros(&file)
                    .into_iter()
                    .map(move |root| (file.path.clone(), root))
            })
            .filter(|(_, root)| property_keys(&root.to_value()) == wanted);
        let mut best: Option<(bool, Self)> = None;
        for (file, root) in candidates {
            let same_title = root.to_value().get("title") == spec.get("title");
            if best.as_ref().is_none_or(|(b, _)| same_title && !b) {
                best = Some((same_title, Self { file, root }));
            }
        }
        best.map(|(_, s)| s)
    }
}

impl SpecSource for MacroSpec {
    fn file(&self) -> &Path {
        &self.file
    }

    fn line_of(&self, pointer: &str) -> Option<usize> {
        self.root.get(pointer).map(|n| n.start().line)
    }

    fn set(&self, pointer: &str, key: &str, value: &Value) -> Result<FileEdit, String> {
        let source = SourceFile::read(&self.file)?;
        let node = self.root.get(pointer).ok_or_else(|| {
            format!(
                "{pointer} is not in the json! block of {}",
                self.file.display()
            )
        })?;
        let edit = node
            .set_edit(&source, key, value)
            .ok_or_else(|| format!("{pointer} is not an object in {}", self.file.display()))?;
        Ok(FileEdit {
            path: self.file.clone(),
            before: Some(source.text.clone()),
            after: apply_edits(&source.text, vec![edit])?,
        })
    }
}
