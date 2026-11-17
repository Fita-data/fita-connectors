//! Everything a rule needs: the project, the scenario, and the connector runs shared by rules.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use super::process::{Process, Run};
use super::runner::Runner;
use super::{cargo, fixtures};
use crate::project::Project;
use crate::scenario::{self, Format, Scenario};

pub struct Context {
    pub project: Project,
    pub scenario: Option<Scenario>,
    /// The scenario file that was used or tried.
    pub scenario_file: Option<PathBuf>,
    /// Why there is no scenario, or why it could not be prepared.
    pub scenario_problem: Option<String>,
    /// `None` when the connector does not build.
    pub runner: Option<Runner>,
    pub build_error: Option<String>,
    pub fixtures_dir: PathBuf,
    spec: OnceCell<Run>,
    discover: OnceCell<Option<Run>>,
    full_read: OnceCell<Option<(Value, Run)>>,
}

/// Where one check writes its files. Emptied when the check starts.
struct WorkDir {
    fixtures: PathBuf,
    runs: PathBuf,
}

impl WorkDir {
    fn prepare(root: PathBuf) -> Self {
        let _ = std::fs::remove_dir_all(&root);
        let dir = Self {
            fixtures: root.join("fixtures"),
            runs: root.join("runs"),
        };
        let _ = std::fs::create_dir_all(&dir.fixtures);
        let _ = std::fs::create_dir_all(&dir.runs);
        dir
    }
}

/// The scenario file to use, and the scenario or the reason there is none.
fn load_scenario(
    project: &Project,
    file: Option<PathBuf>,
    prefer: Option<Format>,
) -> (Option<PathBuf>, Result<Scenario, String>) {
    let file = file.or_else(|| scenario::find(&project.dir, prefer));
    let scenario = match &file {
        None => Err(format!(
            "No {} or {} in {}",
            scenario::DOCTOR_FILE,
            scenario::ACCEPTANCE_FILE,
            project.rel_dir
        )),
        Some(path) => scenario::load(path),
    };
    (file, scenario)
}

impl Context {
    /// Builds the connector, loads the scenario and writes its fixtures. `work_dir` defaults to
    /// `target/doctor/<connector>/work`.
    pub fn new(
        project: Project,
        scenario_file: Option<PathBuf>,
        prefer: Option<Format>,
        work_dir: Option<PathBuf>,
    ) -> Self {
        let work = WorkDir::prepare(work_dir.unwrap_or_else(|| project.report_dir().join("work")));
        let (scenario_file, loaded) = load_scenario(&project, scenario_file, prefer);
        let (mut scenario, mut scenario_problem) = match loaded {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e)),
        };
        if let Some(s) = &mut scenario {
            // Substitute first, so setup commands get the real fixture directory too.
            s.substitute_fixtures(&work.fixtures);
            scenario_problem = fixtures::prepare(&project, s.setup.as_ref(), &work.fixtures).err();
        }
        let (runner, build_error) = match cargo::build(&project) {
            Ok(binary) => (
                Some(Runner::new(process(binary, &work.runs, scenario.as_ref()))),
                None,
            ),
            Err(e) => (None, Some(e)),
        };
        Self {
            project,
            scenario,
            scenario_file,
            scenario_problem,
            runner,
            build_error,
            fixtures_dir: work.fixtures,
            spec: OnceCell::new(),
            discover: OnceCell::new(),
            full_read: OnceCell::new(),
        }
    }

    pub fn runner(&self) -> Option<&Runner> {
        self.runner.as_ref()
    }

    pub fn spec_run(&self) -> Option<&Run> {
        let runner = self.runner()?;
        Some(self.spec.get_or_init(|| runner.spec()))
    }

    /// `connectionSpecification` of the first SPEC message.
    pub fn spec(&self) -> Option<&Value> {
        self.spec_run()?
            .of_type("SPEC")
            .first()
            .map(|m| &m["spec"]["connectionSpecification"])
            .filter(|v| v.is_object())
    }

    pub fn main_config(&self) -> Option<&Value> {
        self.scenario.as_ref()?.main_config()
    }

    pub fn discover_run(&self) -> Option<&Run> {
        self.discover
            .get_or_init(|| {
                let config = self.main_config()?;
                Some(
                    self.runner()?
                        .discover("discover with the main config", config),
                )
            })
            .as_ref()
    }

    /// The discovered streams.
    pub fn streams(&self) -> Vec<&Value> {
        self.discover_run()
            .and_then(|r| r.of_type("CATALOG").into_iter().next())
            .and_then(|m| m["catalog"]["streams"].as_array())
            .map(|a| a.iter().collect())
            .unwrap_or_default()
    }

    /// Discovered streams selected by the scenario, in catalog order.
    pub fn selected_streams(&self) -> Vec<&Value> {
        let wanted = self.scenario.as_ref().and_then(|s| s.streams.clone());
        self.streams()
            .into_iter()
            .filter(|s| {
                wanted
                    .as_ref()
                    .is_none_or(|w| w.iter().any(|n| s["name"] == n.as_str()))
            })
            .collect()
    }

    /// A configured catalog that reads `streams` in full refresh.
    pub fn catalog_for(streams: &[&Value]) -> Value {
        json!({
            "streams": streams.iter().map(|s| json!({
                "stream": s,
                "sync_mode": "full_refresh",
                "destination_sync_mode": "overwrite"
            })).collect::<Vec<_>>()
        })
    }

    /// The full read of the selected streams without state, and the catalog it used.
    pub fn full_read(&self) -> Option<&(Value, Run)> {
        self.full_read
            .get_or_init(|| {
                let config = self.main_config()?;
                let streams = self.selected_streams();
                if streams.is_empty() {
                    return None;
                }
                let catalog = Self::catalog_for(&streams);
                let run = self.runner()?.read(
                    "full read of the selected streams",
                    config,
                    &catalog,
                    None,
                );
                Some((catalog, run))
            })
            .as_ref()
    }

    /// Why rules that need a config cannot run.
    pub fn missing_config_reason(&self) -> String {
        if let Some(e) = &self.build_error {
            return format!("the connector does not build: {}", first_line(e));
        }
        self.scenario_problem
            .clone()
            .unwrap_or_else(|| "the scenario has no valid config".into())
    }
}

/// The connector process with the scenario's timeout and environment.
fn process(binary: PathBuf, runs: &Path, scenario: Option<&Scenario>) -> Process {
    let mut process = Process::new(binary, runs, Duration::from_secs(120));
    if let Some(s) = scenario {
        process.timeout = s.timeout;
        process.env = s.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    }
    process
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or(text)
}
