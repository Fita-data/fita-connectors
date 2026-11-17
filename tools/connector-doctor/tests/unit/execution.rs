use std::path::{Path, PathBuf};
use std::time::Duration;

use connector_doctor::execution::cargo::{executable, tail};
use connector_doctor::execution::process::Process;
use connector_doctor::execution::runner::{Runner, WorkFiles};
use serde_json::json;

#[test]
fn a_missing_binary_is_a_failed_run() {
    let dir = tempfile::tempdir().unwrap();
    let run = Process::new("/no/such/binary", dir.path(), Duration::from_secs(1)).run("x", &[]);
    assert_eq!(run.exit_code, None);
    assert!(run.stderr.contains("Cannot start"));
    assert!(!run.success());
    assert_eq!(run.outcome(), "exit code killed");
}

#[test]
fn a_slow_process_is_killed_at_the_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let run = Process::new("sleep", dir.path(), Duration::from_millis(100)).run("x", &["5".into()]);
    assert!(run.timed_out);
    assert_eq!(run.outcome(), "timed out");
}

#[test]
fn environment_and_output_parsing() {
    let dir = tempfile::tempdir().unwrap();
    let mut process = Process::new("sh", dir.path(), Duration::from_secs(5));
    process.env = vec![("GREETING".into(), "hello".into())];
    let script = "echo \"$GREETING\"; echo '{\"type\":\"TRACE\",\"trace\":{\"type\":\"ERROR\",\"error\":{\"message\":\"m\",\"internal_message\":\"i\"}}}'; echo '[1]'";
    let run = process.run("x", &["-c".into(), script.into()]);
    assert_eq!(run.lines[0].raw, "hello");
    assert!(run.lines[0].value.is_none());
    assert!(run.lines[2].value.is_none(), "arrays are not messages");
    assert_eq!(run.trace_errors(), ["m (i)"]);
    assert_eq!(run.outcome(), "exit code 0, error: m (i)");
    assert_eq!(run.of_type("TRACE").len(), 1);
}

#[test]
fn the_runner_writes_inputs_and_keeps_every_run() {
    let dir = tempfile::tempdir().unwrap();
    let runner = Runner::new(Process::new("echo", dir.path(), Duration::from_secs(5)));
    let read = runner.read(
        "read",
        &json!({}),
        &json!({"streams": []}),
        Some(&json!([])),
    );
    assert_eq!(read.args.len(), 8, "{:?}", read.args);
    runner.spec();
    runner.check("check", &json!({}));
    runner.discover("discover", &json!({}));
    assert_eq!(runner.runs().len(), 4);
    let files: Vec<PathBuf> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert_eq!(files.len(), 5, "config, catalog, state, config, config");
}

#[test]
fn work_files_get_unique_names() {
    let dir = tempfile::tempdir().unwrap();
    let files = WorkFiles::new(dir.path());
    let a = files.json("config", &json!({}));
    let b = files.raw("config", "{}");
    assert_ne!(a, b);
    assert!(a.starts_with(dir.path()) && Path::new(&b).is_file());
}

#[test]
fn cargo_output_and_tails() {
    let out = [
        json!({"reason": "compiler-artifact", "target": {"name": "other"}, "executable": "/o"})
            .to_string(),
        "not json".to_string(),
        json!({"reason": "compiler-artifact", "target": {"name": "me"}, "executable": null})
            .to_string(),
        json!({"reason": "compiler-artifact", "target": {"name": "me"}, "executable": "/bin/me"})
            .to_string(),
    ]
    .join("\n");
    assert_eq!(executable(&out, "me"), Some(PathBuf::from("/bin/me")));
    assert_eq!(executable(&out, "nobody"), None);
    assert_eq!(tail("a\nb\nc", 2), "b\nc");
}
