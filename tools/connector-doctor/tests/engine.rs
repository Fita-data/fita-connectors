//! The fix engine with a fake `recheck`, so each path can be driven exactly: fixed, reverted,
//! failed, planned and skipped, for every kind of plan.

use std::cell::RefCell;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use connector_doctor::finding::{Finding, FixClass};
use connector_doctor::fix::plan::{Choice, Decision, DecisionKind, FixPlan, TextTarget};
use connector_doctor::fix::{edits_for, format_rust, run_fixes, FixContext, FixRun, FixStatus};
use connector_doctor::project::Project;
use connector_doctor::prompt::{InputMode, Prompter};
use serde_json::Value;

/// A workspace with one tiny crate, `c`, that has no dependencies.
fn workspace() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"c\"]\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("c/src")).unwrap();
    std::fs::write(
        root.join("c/Cargo.toml"),
        "[package]\nname = \"c\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(root.join("c/src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(root.join("c/notes.md"), "Name: PLACEHOLDER\n").unwrap();
    std::env::set_var(
        "CARGO_TARGET_DIR",
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("engine-target"),
    );
    let project = Project::load(&root.join("c")).unwrap();
    (dir, project)
}

fn auto(rule: &'static str, key: &str, plan: FixPlan) -> Finding {
    Finding::error(rule, format!("problem {key}"))
        .key(key)
        .auto(plan)
}

/// `recheck` returns the given finding lists one after the other, then the last one forever.
fn run(project: &Project, apply: bool, answers: &str, lists: Vec<Vec<Finding>>) -> FixRun {
    let lists = RefCell::new(lists);
    let recheck = || -> Result<(Vec<Finding>, Option<Value>), String> {
        let mut l = lists.borrow_mut();
        let next = if l.len() > 1 {
            l.remove(0)
        } else {
            l[0].clone()
        };
        Ok((next, None))
    };
    let mut prompter = Prompter::new(
        InputMode::Always,
        Box::new(Cursor::new(answers.to_string())),
        Box::new(std::io::sink()),
    );
    run_fixes(project, apply, &mut prompter, &recheck).unwrap()
}

fn write(path: &Path, contents: &str) -> FixPlan {
    FixPlan::WriteFile {
        path: path.to_path_buf(),
        contents: contents.into(),
        reason: "test".into(),
    }
}

#[test]
fn a_verified_fix_is_kept() {
    let (_d, p) = workspace();
    let target = p.dir.join("README.md");
    let f = auto("P004", "readme", write(&target, "# C\n"));
    let out = run(&p, true, "", vec![vec![f], vec![]]);
    assert_eq!(out.outcomes[0].status, FixStatus::Fixed);
    assert!(out.outcomes[0].diff.contains("+++ b/c/README.md"));
    assert_eq!(std::fs::read_to_string(target).unwrap(), "# C\n");
}

#[test]
fn a_fix_that_does_not_remove_the_finding_is_reverted() {
    let (_d, p) = workspace();
    let target = p.dir.join("README.md");
    let f = auto("P004", "readme", write(&target, "# C\n"));
    let out = run(&p, true, "", vec![vec![f]]);
    assert!(
        matches!(&out.outcomes[0].status, FixStatus::Reverted(r) if r.contains("still reports"))
    );
    assert!(!target.exists(), "a created file is removed again");
    let left = &out.findings[0];
    assert_eq!(left.fix_class, FixClass::Manual);
    assert!(left
        .how_to_fix
        .starts_with("The automatic fix did not work"));
    assert!(left.plan.is_none());
}

#[test]
fn a_fix_that_causes_a_new_problem_of_the_same_rule_is_reverted() {
    let (_d, p) = workspace();
    let notes = p.dir.join("notes.md");
    let f = auto(
        "P005",
        "a",
        FixPlan::Replace {
            path: notes.clone(),
            old: "PLACEHOLDER".into(),
            new: "Ana".into(),
            reason: "test".into(),
        },
    );
    let other = Finding::error("P005", "new problem").key("b");
    let out = run(&p, true, "", vec![vec![f], vec![other]]);
    assert!(
        matches!(&out.outcomes[0].status, FixStatus::Reverted(r) if r.contains("new problem")),
        "{:?}",
        out.outcomes[0].status
    );
    assert_eq!(
        std::fs::read_to_string(notes).unwrap(),
        "Name: PLACEHOLDER\n"
    );
}

#[test]
fn fixes_that_cannot_be_applied_fail_and_go_to_a_person() {
    let (_d, p) = workspace();
    let missing_text = auto(
        "P005",
        "missing",
        FixPlan::Replace {
            path: p.dir.join("notes.md"),
            old: "NOT THERE".into(),
            new: "x".into(),
            reason: "test".into(),
        },
    );
    let already_member = auto(
        "P001",
        "member",
        FixPlan::AddWorkspaceMember { member: "c".into() },
    );
    let not_rust = auto(
        "W003",
        "syntax",
        write(&p.dir.join("src/main.rs"), "fn main( {"),
    );
    let out = run(
        &p,
        true,
        "",
        vec![vec![missing_text, already_member, not_rust]],
    );
    let reasons: Vec<String> = out
        .outcomes
        .iter()
        .map(|o| match &o.status {
            FixStatus::Failed(r) => r.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert!(reasons[0].contains("no longer contains"), "{reasons:?}");
    assert!(reasons[1].contains("nothing to change"), "{reasons:?}");
    assert!(reasons[2].contains("not valid Rust"), "{reasons:?}");
    assert!(out.findings.iter().all(|f| f.fix_class == FixClass::Manual));
}

#[test]
fn a_rust_change_that_breaks_the_tests_is_reverted() {
    let (_d, p) = workspace();
    let main = p.dir.join("src/main.rs");
    let f = auto(
        "W003",
        "types",
        write(&main, "fn main() {\n    let x: u8 = \"text\";\n}\n"),
    );
    let out = run(&p, true, "", vec![vec![f]]);
    assert!(
        matches!(&out.outcomes[0].status, FixStatus::Reverted(r) if r.contains("cargo test -p c")),
        "{:?}",
        out.outcomes[0].status
    );
    assert_eq!(std::fs::read_to_string(main).unwrap(), "fn main() {}\n");
}

#[test]
fn a_dry_run_previews_every_kind_of_plan_and_writes_nothing() {
    let (_d, p) = workspace();
    let notes = p.dir.join("notes.md");
    let findings = vec![
        auto("P004", "write", write(&p.dir.join("README.md"), "# C\n")),
        auto(
            "P005",
            "replace",
            FixPlan::Replace {
                path: notes.clone(),
                old: "PLACEHOLDER".into(),
                new: "Ana".into(),
                reason: "test".into(),
            },
        ),
        auto(
            "P001",
            "member",
            FixPlan::AddWorkspaceMember { member: "d".into() },
        ),
        auto(
            "P006",
            "several",
            FixPlan::Several(vec![
                write(&p.dir.join("a.txt"), "a\n"),
                write(&p.dir.join("b.txt"), "b\n"),
            ]),
        ),
        auto(
            "W003",
            "rust",
            write(&p.dir.join("src/main.rs"), "fn   main(){ let _x=1; }"),
        ),
        Finding::warning("S004", "a decision")
            .key("d")
            .decide(Decision {
                question: "?".into(),
                kind: DecisionKind::Choose(vec![]),
            }),
    ];
    let out = run(&p, false, "", vec![findings]);
    let statuses: Vec<&FixStatus> = out.outcomes.iter().map(|o| &o.status).collect();
    assert_eq!(statuses[..5], [&FixStatus::Planned; 5]);
    assert_eq!(statuses[5], &FixStatus::Skipped);
    let diffs: String = out.outcomes.iter().map(|o| o.diff.clone()).collect();
    assert!(diffs.contains("--- /dev/null") && diffs.contains("+++ b/c/README.md"));
    assert!(diffs.contains("-Name: PLACEHOLDER") && diffs.contains("+Name: Ana"));
    assert!(diffs.contains("\"d\""), "{diffs}");
    assert!(diffs.contains("+++ b/c/a.txt") && diffs.contains("+++ b/c/b.txt"));
    assert!(
        diffs.contains("+    let _x = 1;"),
        "Rust previews are formatted: {diffs}"
    );
    assert!(!p.dir.join("README.md").exists());
    assert_eq!(
        std::fs::read_to_string(notes).unwrap(),
        "Name: PLACEHOLDER\n"
    );

    // A plan that fails already in the preview.
    let broken = auto(
        "P005",
        "x",
        FixPlan::Replace {
            path: p.dir.join("nope.md"),
            old: "a".into(),
            new: "b".into(),
            reason: "test".into(),
        },
    );
    let out = run(&p, false, "", vec![vec![broken]]);
    assert!(matches!(&out.outcomes[0].status, FixStatus::Failed(r) if r.contains("Cannot read")));
}

#[test]
fn decisions_take_text_choices_and_skips() {
    let (_d, p) = workspace();
    let notes = p.dir.join("notes.md");
    let text = Finding::warning("P008", "name")
        .key("text")
        .decide(Decision {
            question: "Which name?".into(),
            kind: DecisionKind::Text {
                hint: "A synthetic name.".into(),
                target: TextTarget::Placeholder {
                    paths: vec![notes.clone()],
                    placeholder: "PLACEHOLDER".into(),
                },
            },
        });
    let leave = Finding::warning("P006", "leave")
        .key("leave")
        .decide(Decision {
            question: "Replace?".into(),
            kind: DecisionKind::Choose(vec![
                Choice {
                    label: "Yes".into(),
                    plan: Some(write(&p.dir.join("x.txt"), "x")),
                },
                Choice {
                    label: "No".into(),
                    plan: None,
                },
            ]),
        });
    let mut invalid = leave.clone();
    invalid.key = "invalid".into();
    let mut empty = leave.clone();
    empty.key = "empty".into();
    // Answers: the name; option 2 (leave it); 9 (no such option); nothing.
    let out = run(
        &p,
        true,
        "Ana\n2\n9\n\n",
        vec![vec![text, leave, invalid, empty], vec![]],
    );
    assert_eq!(out.outcomes[0].status, FixStatus::Fixed);
    assert_eq!(std::fs::read_to_string(notes).unwrap(), "Name: Ana\n");
    assert!(out.outcomes[1..]
        .iter()
        .all(|o| o.status == FixStatus::Skipped));
}

#[test]
fn a_failing_recheck_stops_the_run() {
    let (_d, p) = workspace();
    let recheck =
        || -> Result<(Vec<Finding>, Option<Value>), String> { Err("cannot build".into()) };
    let mut prompter = Prompter::new(
        InputMode::Never,
        Box::new(Cursor::new("")),
        Box::new(std::io::sink()),
    );
    let err = run_fixes(&p, true, &mut prompter, &recheck)
        .err()
        .expect("error");
    assert_eq!(err, "cannot build");
}

#[test]
fn spec_plans_need_an_emitted_spec() {
    let (_d, p) = workspace();
    let plan = FixPlan::SpecSet {
        pointer: "/properties/a".into(),
        key: "title".into(),
        value: Value::String("A".into()),
    };
    let err = edits_for(
        &plan,
        &FixContext {
            project: &p,
            spec: None,
        },
    )
    .unwrap_err();
    assert!(err.contains("emitted no spec"), "{err}");
    let spec = serde_json::json!({"properties": {"a": {}}});
    let err = edits_for(
        &plan,
        &FixContext {
            project: &p,
            spec: Some(&spec),
        },
    )
    .unwrap_err();
    assert!(
        err.contains("Cannot find where the spec is written"),
        "{err}"
    );
}

#[test]
fn rust_is_formatted_until_stable() {
    assert_eq!(format_rust("fn  f( ){ }").unwrap(), "fn f() {}\n");
    assert!(format_rust("fn f( {")
        .unwrap_err()
        .contains("not valid Rust"));
}

#[test]
fn rust_that_needs_two_rustfmt_passes_ends_stable() {
    let text = "fn f(c: &[u8], wrong: &str) -> Result<u8, String> {\n    let field = match c {\n        [one] => *one,\n        [] => {\n            return Err(format!(\n                \"No Rust field serializes to `{wrong}` in the connector or its workspace dependencies\"\n            ))\n        }\n        many => many[0],\n    };\n    Ok(field)\n}\n";
    let once = format_rust(text).unwrap();
    assert_eq!(
        format_rust(&once).unwrap(),
        once,
        "the result is a fixpoint of rustfmt"
    );
}
