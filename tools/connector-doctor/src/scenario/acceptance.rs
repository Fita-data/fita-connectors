//! `acceptance-test-config.yml`, the scenario format of Airbyte's standard tests. Entries may only
//! use the keys the official loader accepts; anything else is an error, so a file valid here is
//! valid for the official tests too. Unlike the official loader, unknown sections are errors.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value};

use super::{
    base_dir, read_config_file, Format, InvalidConfig, NamedConfig, Scenario, ScenarioFormat,
    ACCEPTANCE_FILE,
};

pub struct AcceptanceFormat;

impl ScenarioFormat for AcceptanceFormat {
    fn format(&self) -> Format {
        Format::Acceptance
    }

    fn file_name(&self) -> &'static str {
        ACCEPTANCE_FILE
    }

    fn parse(&self, text: &str, path: &Path) -> Result<Scenario, String> {
        let doc: Value =
            serde_norway::from_str(text).map_err(|e| format!("{}: {e}", path.display()))?;
        let tests = doc
            .get("acceptance_tests")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("{}: missing `acceptance_tests`", path.display()))?;
        let mut reader = Reader::new(base_dir(path));
        for (section, body) in tests {
            reader.section(section, body);
        }
        reader.finish(path)
    }
}

/// Entry keys the official loader accepts in every section (fields of `ConnectorTestScenario`).
const ENTRY_KEYS: &[&str] = &[
    "config_path",
    "config_dict",
    "configured_catalog_path",
    "empty_streams",
    "status",
    "bypass_reason",
    "validate_schema",
];

/// Legacy keys the official loader still accepts, and ignores, per section.
const LEGACY_KEYS: &[(&str, &[&str])] = &[
    (
        "spec",
        &[
            "spec_path",
            "backward_compatibility_tests_config",
            "deployment_mode",
        ],
    ),
    ("connection", &["deployment_mode"]),
    ("discovery", &["backward_compatibility_tests_config"]),
    (
        "basic_read",
        &[
            "client_container_config",
            "expect_trace_message_on_failure",
            "validate_state_messages",
        ],
    ),
    ("full_refresh", &["client_container_config"]),
];

/// Sections whose configs are read, and so may set read settings.
const READ_SECTIONS: &[&str] = &["basic_read", "full_refresh"];

fn legacy_keys(section: &str) -> &'static [&'static str] {
    LEGACY_KEYS
        .iter()
        .find(|(s, _)| *s == section)
        .map(|(_, k)| *k)
        .unwrap_or(&[])
}

fn is_section(name: &str) -> bool {
    LEGACY_KEYS.iter().any(|(s, _)| *s == name)
}

/// Collects configs and read settings from the entries, and every problem on the way.
struct Reader<'a> {
    base: &'a Path,
    problems: Vec<String>,
    valid: Vec<NamedConfig>,
    invalid: Vec<InvalidConfig>,
    empty_streams: Vec<String>,
    streams: Option<Vec<String>>,
    validate_schema: bool,
}

impl<'a> Reader<'a> {
    fn new(base: &'a Path) -> Self {
        Self {
            base,
            problems: Vec::new(),
            valid: Vec::new(),
            invalid: Vec::new(),
            empty_streams: Vec::new(),
            streams: None,
            validate_schema: true,
        }
    }

    fn section(&mut self, section: &str, body: &Value) {
        if section == "incremental" {
            return; // not collected by the official loader either
        }
        if !is_section(section) {
            self.problems.push(format!("unknown section `{section}`"));
            return;
        }
        for entry in body
            .get("tests")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match entry.as_object() {
                Some(entry) => self.entry(section, entry),
                None => self
                    .problems
                    .push(format!("`{section}` has an entry that is not a mapping")),
            }
        }
    }

    fn entry(&mut self, section: &str, entry: &Map<String, Value>) {
        for key in entry.keys() {
            if !ENTRY_KEYS.contains(&key.as_str()) && !legacy_keys(section).contains(&key.as_str())
            {
                self.problems.push(format!(
                    "`{section}` entry sets `{key}`, which the standard tests do not read"
                ));
            }
        }
        let Some(config) = self.config(entry) else {
            return;
        };
        let name = entry
            .get("config_path")
            .and_then(Value::as_str)
            .unwrap_or("config_dict")
            .to_string();
        match entry.get("status").and_then(Value::as_str).unwrap_or("succeed") {
            "succeed" => {
                if !self.valid.iter().any(|c| c.config == config) {
                    self.valid.push(NamedConfig { name, config });
                }
                if READ_SECTIONS.contains(&section) {
                    self.read_settings(entry);
                }
            }
            "failed" | "exception" => {
                if !self.invalid.iter().any(|c| c.config == config) {
                    self.invalid.push(InvalidConfig {
                        name,
                        config,
                        expect_message: None,
                    });
                }
            }
            status => self.problems.push(format!(
                "`{section}` entry for `{name}` has status `{status}`; use succeed, failed or exception"
            )),
        }
    }

    /// The config of an entry: `config_dict`, or the file at `config_path`.
    fn config(&mut self, entry: &Map<String, Value>) -> Option<Value> {
        if let Some(dict) = entry.get("config_dict") {
            return Some(dict.clone());
        }
        let path = entry.get("config_path").and_then(Value::as_str)?;
        read_config_file(self.base, path)
            .map_err(|e| self.problems.push(e))
            .ok()
    }

    fn read_settings(&mut self, entry: &Map<String, Value>) {
        let names = entry
            .get("empty_streams")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|s| s.get("name").and_then(Value::as_str));
        for name in names {
            if !self.empty_streams.iter().any(|n| n == name) {
                self.empty_streams.push(name.to_string());
            }
        }
        if entry.get("validate_schema") == Some(&Value::Bool(false)) {
            self.validate_schema = false;
        }
        if let Some(path) = entry.get("configured_catalog_path").and_then(Value::as_str) {
            match read_config_file(self.base, path) {
                Ok(catalog) => self.streams = Some(stream_names(&catalog)),
                Err(e) => self.problems.push(e),
            }
        }
    }

    fn finish(self, path: &Path) -> Result<Scenario, String> {
        if !self.problems.is_empty() {
            return Err(format!(
                "{} is not valid for the standard tests:\n- {}",
                path.display(),
                self.problems.join("\n- ")
            ));
        }
        if self.valid.is_empty() {
            return Err(format!("{}: no config with status succeed", path.display()));
        }
        Ok(Scenario {
            file: path.to_path_buf(),
            format: Format::Acceptance,
            setup: None,
            configs: self.valid,
            invalid_configs: self.invalid,
            streams: self.streams,
            empty_streams: self.empty_streams,
            expect_records: BTreeMap::new(),
            validate_schema: self.validate_schema,
            timeout: Duration::from_secs(120),
            env: BTreeMap::new(),
        })
    }
}

fn stream_names(catalog: &Value) -> Vec<String> {
    catalog["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s["stream"]["name"].as_str().map(String::from))
        .collect()
}
