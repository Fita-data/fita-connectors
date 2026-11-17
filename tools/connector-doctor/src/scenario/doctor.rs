//! `doctor.yml`, the scenario format of this repository. Unknown keys are errors, so a typo
//! never switches a check off silently.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

use super::{
    base_dir, read_config_file, Format, InvalidConfig, NamedConfig, Scenario, ScenarioFormat,
    Setup, DOCTOR_FILE,
};

pub struct DoctorFormat;

impl ScenarioFormat for DoctorFormat {
    fn format(&self) -> Format {
        Format::Doctor
    }

    fn file_name(&self) -> &'static str {
        DOCTOR_FILE
    }

    fn parse(&self, text: &str, path: &Path) -> Result<Scenario, String> {
        load_doctor(text, path)
    }
}

/// A config given inline or as a file, exactly one of them.
fn one_config(
    base: &Path,
    what: &str,
    inline: Option<Value>,
    file: Option<String>,
) -> Result<Value, String> {
    match (inline, file) {
        (Some(v), None) => Ok(v),
        (None, Some(f)) => read_config_file(base, &f),
        (Some(_), Some(_)) => Err(format!(
            "{what}: set either `config` or `config_file`, not both"
        )),
        (None, None) => Err(format!("{what}: set `config` or `config_file`")),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoctorFile {
    version: u32,
    #[serde(default)]
    setup: Option<DoctorSetup>,
    configs: Vec<DoctorConfig>,
    #[serde(default)]
    invalid_configs: Vec<DoctorInvalid>,
    #[serde(default)]
    read: DoctorRead,
    #[serde(default)]
    timeout_seconds: Option<u64>,
    #[serde(default)]
    env: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoctorSetup {
    example: Option<String>,
    command: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoctorConfig {
    name: String,
    config: Option<Value>,
    config_file: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoctorInvalid {
    name: String,
    config: Option<Value>,
    config_file: Option<String>,
    expect_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoctorRead {
    streams: Option<Vec<String>>,
    #[serde(default)]
    empty_streams: Vec<String>,
    #[serde(default)]
    expect_records: BTreeMap<String, u64>,
    #[serde(default = "yes")]
    validate_schema: bool,
}

impl Default for DoctorRead {
    /// Same as an empty `read:` section. Derived Default would turn schema validation off.
    fn default() -> Self {
        Self {
            streams: None,
            empty_streams: Vec::new(),
            expect_records: BTreeMap::new(),
            validate_schema: true,
        }
    }
}

fn yes() -> bool {
    true
}

impl DoctorSetup {
    fn into_setup(self, path: &Path) -> Result<Setup, String> {
        match (self.example, self.command) {
            (Some(example), None) => Ok(Setup::Example(example)),
            (None, Some(command)) if !command.is_empty() => Ok(Setup::Command(command)),
            _ => Err(format!(
                "{}: setup needs exactly one of `example` or `command`",
                path.display()
            )),
        }
    }
}

impl DoctorConfig {
    fn into_config(self, base: &Path) -> Result<NamedConfig, String> {
        let what = format!("config {}", self.name);
        Ok(NamedConfig {
            config: one_config(base, &what, self.config, self.config_file)?,
            name: self.name,
        })
    }
}

impl DoctorInvalid {
    fn into_config(self, base: &Path) -> Result<InvalidConfig, String> {
        let what = format!("invalid config {}", self.name);
        Ok(InvalidConfig {
            config: one_config(base, &what, self.config, self.config_file)?,
            name: self.name,
            expect_message: self.expect_message,
        })
    }
}

fn load_doctor(text: &str, path: &Path) -> Result<Scenario, String> {
    let base = base_dir(path);
    let file: DoctorFile =
        serde_norway::from_str(text).map_err(|e| format!("{}: {e}", path.display()))?;
    if file.version != 1 {
        return Err(format!(
            "{}: version {} is not supported, use version: 1",
            path.display(),
            file.version
        ));
    }
    if file.configs.is_empty() {
        return Err(format!(
            "{}: `configs` needs at least one valid config",
            path.display()
        ));
    }
    Ok(Scenario {
        file: path.to_path_buf(),
        format: Format::Doctor,
        setup: file.setup.map(|s| s.into_setup(path)).transpose()?,
        configs: file
            .configs
            .into_iter()
            .map(|c| c.into_config(base))
            .collect::<Result<_, _>>()?,
        invalid_configs: file
            .invalid_configs
            .into_iter()
            .map(|c| c.into_config(base))
            .collect::<Result<_, _>>()?,
        streams: file.read.streams,
        empty_streams: file.read.empty_streams,
        expect_records: file.read.expect_records,
        validate_schema: file.read.validate_schema,
        timeout: Duration::from_secs(file.timeout_seconds.unwrap_or(120)),
        env: file.env,
    })
}
