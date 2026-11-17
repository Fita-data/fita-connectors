//! The connector's commands (`spec`, `check`, `discover`, `read`), with their input files
//! written to the work directory, and a log of every run for the rules that check all output.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::process::{Process, Run};

/// Numbered files in the work directory, so every run keeps its own inputs.
pub struct WorkFiles {
    dir: PathBuf,
    counter: Cell<usize>,
}

impl WorkFiles {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            counter: Cell::new(0),
        }
    }

    /// Writes `value` to a fresh file and returns its path.
    pub fn json(&self, stem: &str, value: &Value) -> PathBuf {
        self.raw(stem, &value.to_string())
    }

    pub fn raw(&self, stem: &str, text: &str) -> PathBuf {
        self.counter.set(self.counter.get() + 1);
        let path = self
            .dir
            .join(format!("{:03}-{stem}.json", self.counter.get()));
        std::fs::write(&path, text).expect("the work directory is writable");
        path
    }
}

pub struct Runner {
    pub process: Process,
    pub files: WorkFiles,
    runs: RefCell<Vec<Run>>,
}

fn arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Runner {
    /// Runs `process` with input files written to its working directory.
    pub fn new(process: Process) -> Self {
        Self {
            files: WorkFiles::new(&process.cwd),
            process,
            runs: RefCell::new(Vec::new()),
        }
    }

    /// Every run so far.
    pub fn runs(&self) -> Vec<Run> {
        self.runs.borrow().clone()
    }

    pub fn spec(&self) -> Run {
        self.run("spec", &["spec".into()])
    }

    pub fn check(&self, label: &str, config: &Value) -> Run {
        let config = self.files.json("config", config);
        self.run(label, &["check".into(), "--config".into(), arg(&config)])
    }

    pub fn discover(&self, label: &str, config: &Value) -> Run {
        let config = self.files.json("config", config);
        self.run(label, &["discover".into(), "--config".into(), arg(&config)])
    }

    /// `state` is written as given, so callers can pass any shape, valid or not.
    pub fn read(&self, label: &str, config: &Value, catalog: &Value, state: Option<&Value>) -> Run {
        let mut args = vec![
            "read".to_string(),
            "--config".into(),
            arg(&self.files.json("config", config)),
            "--catalog".into(),
            arg(&self.files.json("catalog", catalog)),
        ];
        if let Some(state) = state {
            args.push("--state".into());
            args.push(arg(&self.files.json("state", state)));
        }
        self.run(label, &args)
    }

    pub fn run(&self, label: &str, args: &[String]) -> Run {
        let run = self.process.run(label, args);
        self.runs.borrow_mut().push(run.clone());
        run
    }
}
