//! Running one connector process with a timeout, and its parsed output.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Line {
    /// 1-based line number in stdout.
    pub number: usize,
    pub raw: String,
    pub value: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct Run {
    /// What the doctor was checking, like `read with the final state of the previous sync`.
    pub label: String,
    pub args: Vec<String>,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
    pub lines: Vec<Line>,
}

impl Run {
    pub fn success(&self) -> bool {
        self.exit_code == Some(0) && !self.timed_out
    }

    /// Parsed JSON objects with a `type`, in order.
    pub fn messages(&self) -> impl Iterator<Item = &Value> {
        self.lines
            .iter()
            .filter_map(|l| l.value.as_ref())
            .filter(|v| v.get("type").is_some())
    }

    pub fn of_type(&self, kind: &str) -> Vec<&Value> {
        self.messages().filter(|m| m["type"] == kind).collect()
    }

    /// Error messages from TRACE errors.
    pub fn trace_errors(&self) -> Vec<String> {
        self.of_type("TRACE")
            .into_iter()
            .filter(|m| m["trace"]["type"] == "ERROR")
            .map(|m| {
                let error = &m["trace"]["error"];
                let mut text = error["message"].as_str().unwrap_or_default().to_string();
                if let Some(internal) = error["internal_message"].as_str() {
                    text.push_str(&format!(" ({internal})"));
                }
                text
            })
            .collect()
    }

    /// A one-line summary of how the run ended, for evidence.
    pub fn outcome(&self) -> String {
        if self.timed_out {
            return "timed out".into();
        }
        let code = self
            .exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "killed".into());
        let errors = self.trace_errors();
        if errors.is_empty() {
            format!("exit code {code}")
        } else {
            format!("exit code {code}, error: {}", errors.join(" | "))
        }
    }
}

/// How to start the connector: binary, working directory, timeout and environment.
#[derive(Debug, Clone)]
pub struct Process {
    pub binary: PathBuf,
    pub cwd: PathBuf,
    pub timeout: Duration,
    pub env: Vec<(String, String)>,
}

impl Process {
    pub fn new(binary: impl Into<PathBuf>, cwd: impl Into<PathBuf>, timeout: Duration) -> Self {
        Self {
            binary: binary.into(),
            cwd: cwd.into(),
            timeout,
            env: Vec::new(),
        }
    }

    /// Runs the binary with `args`, killing it at the timeout. A binary that cannot start is a
    /// failed run, not an error.
    pub fn run(&self, label: &str, args: &[String]) -> Run {
        let mut run = Run {
            label: label.into(),
            args: std::iter::once(self.binary.to_string_lossy().into_owned())
                .chain(args.iter().cloned())
                .collect(),
            exit_code: None,
            timed_out: false,
            stdout: String::new(),
            stderr: String::new(),
            lines: Vec::new(),
        };
        let mut child = match self.spawn(args) {
            Ok(child) => child,
            Err(e) => {
                run.stderr = format!("Cannot start {}: {e}", self.binary.display());
                return run;
            }
        };
        let stdout = read_in_background(child.stdout.take());
        let stderr = read_in_background(child.stderr.take());
        let (status, timed_out) = self.wait(&mut child);
        run.exit_code = status.and_then(|s| s.code());
        run.timed_out = timed_out;
        run.stdout = stdout.join().unwrap_or_default();
        run.stderr = stderr.join().unwrap_or_default();
        run.lines = parse_lines(&run.stdout);
        run
    }

    fn spawn(&self, args: &[String]) -> std::io::Result<Child> {
        Command::new(&self.binary)
            .args(args)
            .current_dir(&self.cwd)
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    /// Waits for the process; kills it at the timeout. An error from `try_wait` counts as still
    /// running, so the timeout still applies.
    fn wait(&self, child: &mut Child) -> (Option<ExitStatus>, bool) {
        let start = Instant::now();
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                return (Some(status), false);
            }
            if start.elapsed() > self.timeout {
                let _ = child.kill();
                return (child.wait().ok(), true);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Reads a pipe to the end on its own thread, so a full pipe never blocks the process.
fn read_in_background(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    })
}

fn parse_lines(stdout: &str) -> Vec<Line> {
    stdout
        .lines()
        .enumerate()
        .map(|(i, raw)| Line {
            number: i + 1,
            raw: raw.to_string(),
            value: serde_json::from_str::<Value>(raw)
                .ok()
                .filter(Value::is_object),
        })
        .collect()
}
