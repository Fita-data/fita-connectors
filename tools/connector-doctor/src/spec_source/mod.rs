//! Where the connector spec is written, and editing it there.
//!
//! Each place a spec can live is a [`SpecSource`] strategy: a JSON file ([`json_file`]) or a
//! `json!` block in the connector's Rust code ([`rust_macro`]). [`find_spec_source`] picks the
//! one that matches the spec the binary emits.

pub mod json_file;
pub mod json_macro;
pub mod rust_macro;

use std::path::Path;

use serde_json::Value;

use crate::file_edit::FileEdit;
use crate::finding::Location;
use crate::project::Project;

pub trait SpecSource {
    fn file(&self) -> &Path;
    /// 1-based line of the value at a JSON pointer, when the source can tell.
    fn line_of(&self, pointer: &str) -> Option<usize>;
    /// Sets `key` to `value` on the object at `pointer`.
    fn set(&self, pointer: &str, key: &str, value: &Value) -> Result<FileEdit, String>;
}

/// The source of the emitted `spec` among the connector's files: a JSON file with exactly that
/// spec first, else the `json!` block that matches it best.
pub fn find_spec_source(project: &Project, spec: &Value) -> Option<Box<dyn SpecSource>> {
    json_file::JsonFileSpec::find(project, spec)
        .map(|s| Box::new(s) as Box<dyn SpecSource>)
        .or_else(|| rust_macro::MacroSpec::find(project, spec).map(|s| Box::new(s) as _))
}

/// Answers where values of the spec are written, finding the source once.
pub struct SpecLocator<'a> {
    project: &'a Project,
    source: Option<Box<dyn SpecSource>>,
}

impl<'a> SpecLocator<'a> {
    pub fn new(project: &'a Project, spec: &Value) -> Self {
        Self {
            project,
            source: find_spec_source(project, spec),
        }
    }

    /// File and line of a JSON pointer in the spec source, for reports.
    pub fn at(&self, pointer: &str) -> Option<Location> {
        let source = self.source.as_ref()?;
        Some(Location {
            file: self.project.relative(source.file()),
            line: source.line_of(pointer),
        })
    }
}

/// File and line of a JSON pointer in the spec source. Use [`SpecLocator`] for several.
pub fn locate(project: &Project, spec: &Value, pointer: &str) -> Option<Location> {
    SpecLocator::new(project, spec).at(pointer)
}

/// Sets `key` to `value` on the object at `pointer` of the spec, where the spec is written.
pub fn set(
    project: &Project,
    spec: &Value,
    pointer: &str,
    key: &str,
    value: &Value,
) -> Result<FileEdit, String> {
    find_spec_source(project, spec)
        .ok_or("Cannot find where the spec is written: no json! block or spec.json matches the emitted spec")?
        .set(pointer, key, value)
}
