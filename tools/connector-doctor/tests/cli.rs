//! The command line, run as a process.

mod common;

use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::{copy_workspace, target_dir};

fn doctor(args: &[&str], cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_connector-doctor"))
        .args(args)
        .current_dir(cwd)
        .env("CARGO_TARGET_DIR", target_dir())
        .output()
        .unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn git(cwd: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?}");
}

#[test]
fn lists_and_explains_rules() {
    let _fixture = common::fixture_lock();
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = doctor(&["list-rules"], here);
    assert!(list.status.success());
    let out = String::from_utf8_lossy(&list.stdout);
    assert_eq!(
        out.lines().count(),
        connector_doctor::rules::catalogue().len()
    );
    assert!(out.contains("R009  read"));

    let explain = doctor(&["explain", "w003"], here);
    assert!(explain.status.success());
    assert!(text(&explain).contains("connectionStatus"));

    let unknown = doctor(&["explain", "Z999"], here);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(text(&unknown).contains("No rule Z999"));
}

#[test]
fn check_reports_and_exits_with_1_on_errors() {
    let _fixture = common::fixture_lock();
    let (dir, connector) = copy_workspace();
    let out_dir = dir.path().join("out");
    let c = connector.to_str().unwrap();
    let o = out_dir.to_str().unwrap();

    let run = doctor(&["check", c, "--out", o], dir.path());
    assert_eq!(run.status.code(), Some(1), "{}", text(&run));
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("Fixable automatically"), "{stdout}");
    assert!(stdout.contains("W003 error"), "{stdout}");
    assert!(stdout.contains("Report: "), "{stdout}");
    let md = std::fs::read_to_string(out_dir.join("report.md")).unwrap();
    assert!(md.contains("# connector-doctor report: connectors/source-demo"));
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out_dir.join("report.json")).unwrap())
            .unwrap();
    assert!(json["findings"].as_array().unwrap().len() > 3);

    // Filters: one rule of one layer, and verbose output.
    let only = doctor(
        &[
            "check",
            c,
            "--out",
            o,
            "--layer",
            "packaging",
            "--rule",
            "p004",
            "-v",
        ],
        dir.path(),
    );
    let stdout = String::from_utf8_lossy(&only.stdout);
    assert!(stdout.contains("1 errors, 0 warnings"), "{stdout}");
    assert!(
        stdout.contains("do: Write connectors/source-demo/README.md"),
        "{stdout}"
    );

    // Without --out the report goes to <target>/doctor/<connector>.
    let default = doctor(
        &["check", c, "--layer", "packaging", "--rule", "P003"],
        dir.path(),
    );
    assert_eq!(default.status.code(), Some(0), "{}", text(&default));
    assert!(target_dir().join("doctor/source-demo/report.md").is_file());

    // Warnings alone do not fail the run.
    let warn = doctor(&["check", c, "--out", o, "--rule", "P003"], dir.path());
    assert_eq!(warn.status.code(), Some(0), "{}", text(&warn));

    // Asking for a format the connector does not have.
    let none = doctor(
        &[
            "check",
            c,
            "--out",
            o,
            "--layer",
            "packaging",
            "--format",
            "acceptance",
        ],
        dir.path(),
    );
    assert!(text(&none).contains("P009"), "{}", text(&none));
    let doc = doctor(
        &[
            "check",
            c,
            "--out",
            o,
            "--layer",
            "packaging",
            "--format",
            "doctor",
            "--rule",
            "P009",
        ],
        dir.path(),
    );
    assert_eq!(doc.status.code(), Some(0), "{}", text(&doc));
}

#[test]
fn fix_shows_diffs_and_applies_only_on_a_clean_git_tree() {
    let _fixture = common::fixture_lock();
    let (dir, connector) = copy_workspace();
    let out_dir = dir.path().join("out");
    let c = connector.to_str().unwrap();
    let o = out_dir.to_str().unwrap();
    let scope = ["--layer", "packaging,spec", "--rule", "P006,S006"];

    let dry: Vec<&str> = [&["fix", c, "--out", o][..], &scope[..]].concat();
    let run = doctor(&dry, dir.path());
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("[would fix]"), "{stdout}");
    assert!(
        stdout.contains("+++ b/connectors/source-demo/Dockerfile"),
        "{stdout}"
    );
    assert!(!connector.join("Dockerfile").exists());

    let apply: Vec<&str> = [
        &["fix", c, "--out", o, "--apply", "--input", "never"][..],
        &scope[..],
    ]
    .concat();
    let no_git = doctor(&apply, dir.path());
    assert_eq!(no_git.status.code(), Some(2));
    assert!(
        text(&no_git).contains("Not a git repository"),
        "{}",
        text(&no_git)
    );

    git(dir.path(), &["init", "-q"]);
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-qm", "base"]);
    std::fs::write(connector.join("scratch.txt"), "x").unwrap();
    let dirty = doctor(&apply, dir.path());
    assert_eq!(dirty.status.code(), Some(2));
    assert!(
        text(&dirty).contains("uncommitted changes"),
        "{}",
        text(&dirty)
    );

    std::fs::remove_file(connector.join("scratch.txt")).unwrap();
    let clean = doctor(&apply, dir.path());
    let stdout = String::from_utf8_lossy(&clean.stdout);
    assert!(stdout.contains("[fixed]"), "{stdout}");
    assert!(connector.join("Dockerfile").is_file());
    assert_eq!(clean.status.code(), Some(0), "{stdout}");

    let again: Vec<&str> = [
        &[
            "fix",
            c,
            "--out",
            o,
            "--apply",
            "--allow-dirty",
            "--input",
            "never",
        ][..],
        &scope[..],
    ]
    .concat();
    assert_eq!(doctor(&again, dir.path()).status.code(), Some(0));
}

#[test]
fn a_closed_pipe_does_not_crash() {
    let _fixture = common::fixture_lock();
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_connector-doctor"))
        .arg("list-rules")
        .current_dir(here)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
