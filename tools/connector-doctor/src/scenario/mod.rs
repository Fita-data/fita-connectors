//! Test scenarios for a connector: valid and invalid configs, which streams to read, and how to
//! create fixtures.
//!
//! Each file format is a [`ScenarioFormat`] strategy that loads into the same [`Scenario`]:
//! [`doctor::DoctorFormat`] for `doctor.yml`, and [`acceptance::AcceptanceFormat`] for Airbyte's
//! `acceptance-test-config.yml`. [`find`] and [`load`] pick the format by file name.

pub mod acceptance;
pub mod doctor;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

pub const DOCTOR_FILE: &str = "doctor.yml";
pub const ACCEPTANCE_FILE: &str = "acceptance-test-config.yml";
/// Replaced in every string of a config by the directory the fixtures were written to.
pub const FIXTURES_PLACEHOLDER: &str = "{fixtures}";
/// Example that generates fixtures when a scenario does not say how. Used by the acceptance format,
/// which has no place to declare it.
pub const DEFAULT_FIXTURE_EXAMPLE: &str = "doctor_fixtures";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Doctor,
    Acceptance,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Setup {
    /// `cargo run -p <connector> --example <name> -- <fixtures dir>`
    Example(String),
    /// A command run from the connector directory, with `{fixtures}` replaced.
    Command(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedConfig {
    pub name: String,
    pub config: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InvalidConfig {
    pub name: String,
    pub config: Value,
    /// Text the failure message must contain, so the user can act on it.
    pub expect_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub file: PathBuf,
    pub format: Format,
    pub setup: Option<Setup>,
    /// Configs that must work. The first one drives discover and read.
    pub configs: Vec<NamedConfig>,
    pub invalid_configs: Vec<InvalidConfig>,
    /// Streams to read. All discovered streams when not given.
    pub streams: Option<Vec<String>>,
    /// Streams that may return no records.
    pub empty_streams: Vec<String>,
    pub expect_records: BTreeMap<String, u64>,
    /// Whether records are validated against their stream schema.
    pub validate_schema: bool,
    pub timeout: Duration,
    /// Environment variables for every connector process.
    pub env: BTreeMap<String, String>,
}

impl Scenario {
    pub fn main_config(&self) -> Option<&Value> {
        self.configs.first().map(|c| &c.config)
    }

    /// Replaces `{fixtures}` in every string of every config.
    pub fn substitute_fixtures(&mut self, dir: &Path) {
        let dir = dir.to_string_lossy();
        for c in &mut self.configs {
            replace_in(&mut c.config, &dir);
        }
        for c in &mut self.invalid_configs {
            replace_in(&mut c.config, &dir);
        }
        if let Some(Setup::Command(args)) = &mut self.setup {
            for a in args {
                *a = a.replace(FIXTURES_PLACEHOLDER, &dir);
            }
        }
    }
}

fn replace_in(value: &mut Value, dir: &str) {
    match value {
        Value::String(s) if s.contains(FIXTURES_PLACEHOLDER) => {
            *s = s.replace(FIXTURES_PLACEHOLDER, dir);
        }
        Value::Array(items) => items.iter_mut().for_each(|v| replace_in(v, dir)),
        Value::Object(map) => map.values_mut().for_each(|v| replace_in(v, dir)),
        _ => {}
    }
}

/// A scenario file format.
pub trait ScenarioFormat: Sync {
    fn format(&self) -> Format;
    /// The file name the format uses in a connector directory.
    fn file_name(&self) -> &'static str;
    /// Parses the text of a file at `path`; relative paths in it are relative to its directory.
    fn parse(&self, text: &str, path: &Path) -> Result<Scenario, String>;
}

/// Every format, in the order `find` prefers them.
pub static FORMATS: [&dyn ScenarioFormat; 2] =
    [&doctor::DoctorFormat, &acceptance::AcceptanceFormat];

fn format_of(format: Format) -> &'static dyn ScenarioFormat {
    FORMATS
        .iter()
        .copied()
        .find(|f| f.format() == format)
        .expect("every format is registered")
}

/// The scenario file of a connector: the preferred format, or the first format that has a file.
pub fn find(dir: &Path, prefer: Option<Format>) -> Option<PathBuf> {
    let candidates: Vec<&dyn ScenarioFormat> = match prefer {
        Some(format) => vec![format_of(format)],
        None => FORMATS.to_vec(),
    };
    candidates
        .into_iter()
        .map(|f| dir.join(f.file_name()))
        .find(|p| p.is_file())
}

/// Loads a scenario file; the format comes from the file name.
pub fn load(path: &Path) -> Result<Scenario, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let is_acceptance = path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with("acceptance-test-config"));
    let format = if is_acceptance {
        Format::Acceptance
    } else {
        Format::Doctor
    };
    format_of(format).parse(&text, path)
}

/// The directory relative paths in a scenario file start from.
pub(crate) fn base_dir(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

/// Reads a JSON config file, relative to `base`.
pub(crate) fn read_config_file(base: &Path, rel: &str) -> Result<Value, String> {
    let path = base.join(rel);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("Cannot read config {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("Invalid JSON in {}: {e}", path.display()))
}
