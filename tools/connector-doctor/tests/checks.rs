//! Every rule against tools/mock-source: silent on the healthy mock, and firing on the fault
//! that breaks it.

use std::path::PathBuf;

use connector_doctor::finding::{Finding, FixClass, Severity};
use connector_doctor::rules::Layer;
use connector_doctor::{check, Options};
use serde_json::json;

fn mock_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../mock-source")
}

/// Layers that run the connector. Packaging is left out because the mock has no Dockerfile.
const RUNTIME: &[Layer] = &[
    Layer::Wire,
    Layer::Tolerance,
    Layer::Spec,
    Layer::Check,
    Layer::Discover,
    Layer::Read,
];

struct Run {
    faults: Vec<&'static str>,
    spec_faults: Vec<&'static str>,
    extra: &'static str,
}

fn doctor(run: Run) -> Vec<Finding> {
    let dir = tempfile::tempdir().unwrap();
    let config = json!({
        "api_key": "mock-key-abcdefgh",
        "pin": 12_345_678,
        "auth": {"method": "token", "token": "token-secret-abcdef"},
        "faults": run.faults
    });
    let invalid = json!({"faults": run.faults});
    let scenario = format!(
        "version: 1\nenv:\n  MOCK_SOURCE_FAULTS: \"{}\"\nconfigs:\n  - name: default\n    config: {config}\ninvalid_configs:\n  - name: no key\n    config: {invalid}\n    expect_message: api_key\n{}",
        run.spec_faults.join(","),
        run.extra
    );
    let path = dir.path().join("doctor.yml");
    std::fs::write(&path, scenario).unwrap();
    let options = Options {
        connector: mock_dir(),
        scenario: Some(path),
        layers: RUNTIME.to_vec(),
        work_dir: Some(dir.path().join("work")),
        ..Options::default()
    };
    check(&options).unwrap().findings
}

fn problems(findings: &[Finding]) -> Vec<String> {
    findings
        .iter()
        .filter(|f| f.severity != Severity::Skipped)
        .map(|f| format!("{} {}", f.rule, f.title))
        .collect()
}

fn fault(faults: &[&'static str]) -> Vec<Finding> {
    doctor(Run {
        faults: faults.to_vec(),
        spec_faults: Vec::new(),
        extra: "",
    })
}

#[test]
fn healthy_mock_has_no_problems() {
    let findings = doctor(Run {
        faults: Vec::new(),
        spec_faults: Vec::new(),
        extra: "",
    });
    assert_eq!(problems(&findings), Vec::<String>::new());
    assert!(
        findings.iter().all(|f| f.severity != Severity::Skipped),
        "{findings:#?}"
    );
}

/// (fault, rule that must fire)
const CASES: &[(&str, &str)] = &[
    ("snake_status", "W003"),
    ("print_plain", "W001"),
    ("bad_log_level", "W002"),
    ("seconds_timestamp", "W005"),
    ("snake_source_stats", "W004"),
    ("strict_sync_mode", "T001"),
    ("strict_state", "T002"),
    ("reject_unknown_state_stream", "T002"),
    ("reject_extra_config", "T003"),
    ("check_fails", "C001"),
    ("check_crash", "C002"),
    ("accept_invalid", "C002"),
    ("dup_stream", "D002"),
    ("no_sync_modes", "D004"),
    ("pk_missing", "D005"),
    ("closed_schema", "D006"),
    ("resumable_no_cursor", "D007"),
    ("fail_read", "R001"),
    ("fail_without_trace", "R001"),
    ("record_unknown_stream", "R002"),
    ("wrong_type", "R003"),
    ("null_pk", "R004"),
    ("no_final_state", "R005"),
    ("no_stream_status", "R006"),
    ("wrong_count", "R007"),
    ("ignore_completion", "R009"),
    ("bad_resume", "R010"),
    ("not_resumable", "R011"),
    ("unstable_pk", "R012"),
    ("leak_secret", "R013"),
    ("leak_secret_stderr", "R013"),
    ("vague_check_message", "C003"),
    ("empty_check_message", "C003"),
    ("check_twice", "C001"),
    ("no_payload", "W003"),
    ("discover_fails", "D001"),
    ("invalid_stream_schema", "D003"),
    ("pk_object", "D005"),
    ("allof_schema", "D006"),
    ("incremental_no_cursor", "D007"),
    ("incremental_missing_cursor_field", "D007"),
    ("bad_airbyte_type", "D008"),
    ("error_but_success", "R001"),
    ("dup_pk", "R004"),
    ("late_started", "R006"),
    ("no_complete", "R006"),
    ("next_sync_fails", "R009"),
    ("extra_record_field", "W004"),
    ("reject_null_fields", "T001"),
    ("no_streams", "D002"),
    ("odd_messages", "W003"),
    ("future_timestamp", "W005"),
    ("empty_orders", "R008"),
    ("unknown_variant_other", "T001"),
];

#[test]
fn every_fault_is_caught_by_its_rule() {
    let mut missed = Vec::new();
    for (f, rule) in CASES {
        let findings = fault(&[f]);
        if !findings
            .iter()
            .any(|x| x.rule == *rule && x.severity != Severity::Skipped)
        {
            missed.push(format!(
                "{f} should trigger {rule}, got {:?}",
                problems(&findings)
            ));
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

#[test]
fn spec_faults_are_caught() {
    for (f, rule, class) in [
        ("unmarked_secret", "S004", FixClass::Decision),
        ("no_docs_url", "S011", FixClass::Manual),
        ("spec_twice", "S001", FixClass::Manual),
        ("spec_no_connection_spec", "S002", FixClass::Manual),
        ("spec_invalid_schema", "S002", FixClass::Manual),
        ("spec_required_missing", "S003", FixClass::Manual),
        ("spec_secret_object", "S005", FixClass::Manual),
        ("spec_no_title", "S006", FixClass::Auto),
        ("spec_no_description", "S007", FixClass::Decision),
        ("spec_oneof_no_const", "S008", FixClass::Manual),
        ("spec_bad_default", "S009", FixClass::Manual),
        ("spec_local_path", "S010", FixClass::Manual),
        ("spec_missing", "S001", FixClass::Manual),
        ("spec_invalid_property", "S002", FixClass::Manual),
        ("empty_check_message", "C003", FixClass::Manual),
    ] {
        let findings = doctor(Run {
            faults: Vec::new(),
            spec_faults: vec![f],
            extra: "",
        });
        let hit = findings.iter().find(|x| x.rule == rule);
        assert!(
            hit.is_some_and(|h| h.fix_class == class),
            "{f}: {:?}",
            problems(&findings)
        );
    }
}

#[test]
fn scenario_expectations() {
    let findings = doctor(Run {
        faults: Vec::new(),
        spec_faults: Vec::new(),
        extra: "read:\n  expect_records: {users: 99}\n",
    });
    assert!(
        findings.iter().any(|f| f.rule == "R008"),
        "{:?}",
        problems(&findings)
    );

    let findings = doctor(Run {
        faults: vec!["check_crash"],
        spec_faults: Vec::new(),
        extra: "",
    });
    assert!(
        !findings.iter().any(|f| f.rule == "C003"),
        "a crash is C002, not C003"
    );
}

#[test]
fn auto_findings_carry_a_plan() {
    let findings = fault(&["snake_status", "strict_sync_mode"]);
    let w003 = findings.iter().find(|f| f.rule == "W003").expect("W003");
    assert_eq!(w003.fix_class, FixClass::Auto);
    assert!(format!("{:?}", w003.plan).contains("connectionStatus"));
    let t001 = findings.iter().find(|f| f.rule == "T001").expect("T001");
    assert_eq!(t001.fix_class, FixClass::Auto);
    assert!(format!("{:?}", t001.plan).contains("soft_delete"));
}

#[test]
fn a_hanging_read_times_out() {
    let findings = doctor(Run {
        faults: vec!["hang"],
        spec_faults: Vec::new(),
        extra: "timeout_seconds: 1\n",
    });
    let r001 = findings.iter().find(|f| f.rule == "R001").expect("R001");
    assert!(
        r001.evidence.iter().any(|e| e.contains("timed out")),
        "{r001:?}"
    );
}

#[test]
fn manual_tolerance_findings_explain_what_to_accept() {
    let findings = fault(&["reject_null_fields", "reject_unknown_state_stream"]);
    let t001 = findings.iter().find(|f| f.rule == "T001").expect("T001");
    assert_eq!(t001.fix_class, FixClass::Manual);
    let t002 = findings.iter().find(|f| f.rule == "T002").expect("T002");
    assert_eq!(t002.fix_class, FixClass::Manual);
}

fn packaging_with_scenario(text: &str) -> Vec<Finding> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doctor.yml");
    std::fs::write(&path, text).unwrap();
    check(&Options {
        connector: mock_dir(),
        scenario: Some(path),
        layers: vec![Layer::Packaging],
        work_dir: Some(dir.path().join("work")),
        ..Options::default()
    })
    .unwrap()
    .findings
}

#[test]
fn setup_commands_and_their_failures() {
    // The command gets the real fixture directory, and nothing is reported. The directory goes to
    // sh as its own argument ($1), not inside the script, so spaces or backslashes in the path
    // (like a user name with a space) cannot split it.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doctor.yml");
    std::fs::write(
        &path,
        "version: 1\nconfigs: [{name: a, config: {api_key: mock-key-abcdefgh}}]\nsetup:\n  command: [sh, -c, 'echo synthetic > \"$1/ready.txt\"', sh, '{fixtures}']\n",
    )
    .unwrap();
    let work = dir.path().join("work");
    let checked = check(&Options {
        connector: mock_dir(),
        scenario: Some(path),
        layers: vec![Layer::Packaging, Layer::Check],
        work_dir: Some(work.clone()),
        ..Options::default()
    })
    .unwrap();
    assert!(work.join("fixtures/ready.txt").is_file());
    assert!(
        !checked.findings.iter().any(|f| f.rule == "P009"),
        "{:?}",
        problems(&checked.findings)
    );
    assert!(
        checked.findings.iter().any(|f| f.rule == "P004"),
        "packaging ran"
    );

    for setup in [
        "setup:\n  command: [sh, -c, \"exit 3\"]\n",
        "setup:\n  command: [no-such-program-xyz]\n",
        "setup:\n  example: no_such_example\n",
    ] {
        let findings = packaging_with_scenario(&format!(
            "version: 1\nconfigs: [{{name: a, config: {{api_key: mock-key-abcdefgh}}}}]\n{setup}"
        ));
        let p009 = findings
            .iter()
            .find(|f| f.rule == "P009")
            .unwrap_or_else(|| panic!("{setup}: {:?}", problems(&findings)));
        assert_eq!(p009.title, "The scenario file cannot be used", "{setup}");
    }
}

#[test]
fn rules_that_cannot_run_are_reported_as_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doctor.yml");
    std::fs::write(
        &path,
        "version: 1\nconfigs: [{name: a, config: {api_key: mock-key-abcdefgh, faults: [fail_read]}}]\n",
    )
    .unwrap();
    let checked = check(&Options {
        connector: mock_dir(),
        scenario: Some(path),
        layers: vec![Layer::Tolerance],
        work_dir: Some(dir.path().join("work")),
        ..Options::default()
    })
    .unwrap();
    assert!(
        checked
            .findings
            .iter()
            .any(|f| f.rule == "T001" && f.severity == Severity::Skipped),
        "{:?}",
        checked.findings
    );
}

#[test]
fn details_of_odd_output() {
    let findings = fault(&["odd_messages", "future_timestamp"]);
    let titles: Vec<String> = findings
        .iter()
        .map(|f| format!("{} {}", f.rule, f.title))
        .collect();
    assert!(
        titles
            .iter()
            .any(|t| t == "W003 STREAM payload is under `Stream` instead of `stream`"),
        "{titles:?}"
    );
    let nested = findings
        .iter()
        .find(|f| f.title.contains("`Stream`"))
        .unwrap();
    assert!(
        format!("{:?}", nested.plan).contains("/state"),
        "{:?}",
        nested.plan
    );
    assert!(
        titles
            .iter()
            .any(|t| t.starts_with("W003 STATE message has no `state` payload")),
        "{titles:?}"
    );
    assert!(
        titles
            .iter()
            .any(|t| t.starts_with("W002 A HEARTBEAT message")),
        "{titles:?}"
    );
    assert!(
        !titles.iter().any(|t| t.starts_with("W001")),
        "blank lines are not reported: {titles:?}"
    );
    let w005 = findings.iter().find(|f| f.rule == "W005").unwrap();
    assert!(
        !w005.how_to_fix.contains("looks like seconds"),
        "{}",
        w005.how_to_fix
    );

    let other = fault(&["unknown_variant_other"]);
    let t001 = other.iter().find(|f| f.rule == "T001").unwrap();
    assert_eq!(t001.key, "value:nothing");
    assert_eq!(t001.fix_class, FixClass::Manual);
}

#[test]
fn scenario_can_allow_empty_streams_and_turn_off_schema_checks() {
    let findings = doctor(Run {
        faults: vec!["empty_orders", "wrong_type"],
        spec_faults: Vec::new(),
        extra: "read:\n  empty_streams: [orders]\n  validate_schema: false\n",
    });
    assert!(
        !findings
            .iter()
            .any(|f| f.rule == "R008" || f.rule == "R003"),
        "{:?}",
        problems(&findings)
    );
}

#[test]
fn a_keyless_resumable_stream_alone() {
    let findings = doctor(Run {
        faults: Vec::new(),
        spec_faults: Vec::new(),
        extra: "read:\n  streams: [notes]\n",
    });
    assert_eq!(problems(&findings), Vec::<String>::new());
}
