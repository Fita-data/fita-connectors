//! A spec kept in `spec.json` or `src/spec.json`.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::SpecSource;
use crate::file_edit::FileEdit;
use crate::project::Project;

pub struct JsonFileSpec {
    file: PathBuf,
}

impl JsonFileSpec {
    /// The first JSON file that holds exactly `spec`.
    pub fn find(project: &Project, spec: &Value) -> Option<Self> {
        ["spec.json", "src/spec.json"]
            .iter()
            .map(|name| project.dir.join(name))
            .find(|path| {
                std::fs::read_to_string(path)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                    .as_ref()
                    == Some(spec)
            })
            .map(|file| Self { file })
    }
}

impl SpecSource for JsonFileSpec {
    fn file(&self) -> &Path {
        &self.file
    }

    fn line_of(&self, _pointer: &str) -> Option<usize> {
        None
    }

    fn set(&self, pointer: &str, key: &str, value: &Value) -> Result<FileEdit, String> {
        let before = std::fs::read_to_string(&self.file).map_err(|e| e.to_string())?;
        let mut doc: Value = serde_json::from_str(&before).map_err(|e| e.to_string())?;
        doc.pointer_mut(pointer)
            .and_then(Value::as_object_mut)
            .ok_or_else(|| format!("{pointer} is not an object in {}", self.file.display()))?
            .insert(key.to_string(), value.clone());
        let after = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())? + "\n";
        Ok(FileEdit {
            path: self.file.clone(),
            before: Some(before),
            after,
        })
    }
}
