use connector_doctor::finding::{Finding, Location, Severity};
use connector_doctor::fix::plan::{Decision, DecisionKind, FixPlan};
use connector_doctor::fix::{FixOutcome, FixStatus};
use connector_doctor::report::{
    JsonRenderer, MarkdownRenderer, Renderer, Report, TerminalRenderer,
};

fn outcome(title: &str, status: FixStatus, diff: &str) -> FixOutcome {
    FixOutcome {
        rule: "P004",
        fingerprint: title.into(),
        title: title.into(),
        status,
        diff: diff.into(),
    }
}

fn report() -> Report {
    let loc = Some(Location {
        file: "src/a.rs".into(),
        line: Some(4),
    });
    Report {
        connector: "connectors/x".into(),
        protocol_version: "0.18.0".into(),
        scenario: None,
        findings: vec![
            Finding::error("W003", "auto one")
                .location(loc.clone())
                .auto(FixPlan::AddWorkspaceMember { member: "x".into() }),
            Finding::warning("S007", "decide one").decide(Decision {
                question: "Q?".into(),
                kind: DecisionKind::Choose(vec![]),
            }),
            Finding::error("R009", "manual one")
                .location(loc)
                .evidence("seen this")
                .manual("do that\nsecond line"),
            Finding::skipped("T001", "Not checked: no config"),
        ],
        fixes: vec![
            outcome("fixed", FixStatus::Fixed, "+x"),
            outcome("planned", FixStatus::Planned, ""),
            outcome("reverted", FixStatus::Reverted("why\nmore".into()), ""),
            outcome("failed", FixStatus::Failed("because".into()), ""),
            outcome("skipped", FixStatus::Skipped, ""),
        ],
    }
}

#[test]
fn counts() {
    let r = report();
    assert!(r.has_errors());
    assert_eq!(
        (
            r.count(Severity::Error),
            r.count(Severity::Warning),
            r.count(Severity::Skipped)
        ),
        (2, 1, 1)
    );
    assert_eq!(r.totals(), "2 errors, 1 warnings, 1 checks skipped");
    assert_eq!(r.problems().count(), 3);
}

#[test]
fn terminal() {
    let t = TerminalRenderer { verbose: false }.render(&report());
    for part in [
        "scenario none",
        "2 errors, 1 warnings, 1 checks skipped",
        "[fixed]",
        "[would fix]",
        "[reverted: why]",
        "[failed: because]",
        "[skipped]",
        "Fixable automatically",
        "at src/a.rs:4",
        "Needs your decision",
        "Needs a person",
        "do: do that",
        "seen: seen this",
        "Skipped:",
        "T001 Not checked",
    ] {
        assert!(t.contains(part), "{part}\n{t}");
    }
    assert!(!t.contains("      +x"), "diffs only when verbose");
    let v = TerminalRenderer { verbose: true }.render(&report());
    assert!(v.contains("      +x"), "{v}");
    assert!(
        v.contains("do: Add `x`"),
        "verbose shows the fix of auto findings: {v}"
    );
}

#[test]
fn markdown_json_and_files() {
    let r = report();
    let md = MarkdownRenderer.render(&r);
    for part in [
        "# connector-doctor report: connectors/x",
        "## Fixes",
        "```diff\n+x\n```",
        "## Needs a person",
        "Where: `src/a.rs:4`",
        "What to do: do that",
        "```\nseen this\n```",
        "## Needs a decision",
        "## Fixable automatically",
        "## Skipped",
        "- T001 Not checked",
    ] {
        assert!(md.contains(part), "{part}\n{md}");
    }
    let json: serde_json::Value = serde_json::from_str(&JsonRenderer.render(&r)).unwrap();
    assert_eq!(json["findings"][0]["fix_class"], "auto");
    assert_eq!(json["fixes"][2]["status"]["status"], "reverted");
    let dir = tempfile::tempdir().unwrap();
    let (m, j) = r.write(&dir.path().join("out")).unwrap();
    assert!(m.is_file() && j.is_file());
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();
    assert!(r.write(&file).is_err(), "cannot write under a file");
}

#[test]
fn an_empty_report_has_only_the_header() {
    let r = Report {
        connector: "c".into(),
        protocol_version: "p".into(),
        scenario: Some("doctor.yml".into()),
        findings: Vec::new(),
        fixes: Vec::new(),
    };
    assert!(!r.has_errors());
    assert_eq!(TerminalRenderer { verbose: true }.render(&r), "connector-doctor: c (Airbyte protocol p, scenario doctor.yml)\n0 errors, 0 warnings, 0 checks skipped\n\n");
}
