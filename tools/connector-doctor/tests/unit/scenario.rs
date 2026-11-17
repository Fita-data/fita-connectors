use std::path::{Path, PathBuf};
use std::time::Duration;

use connector_doctor::scenario::{find, load, Format, Setup, ACCEPTANCE_FILE, DOCTOR_FILE};

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

fn load_error(name: &str, text: &str, extra: &[(&str, &str)]) -> String {
    let dir = tempfile::tempdir().unwrap();
    for (f, t) in extra {
        write(dir.path(), f, t);
    }
    load(&write(dir.path(), name, text)).unwrap_err()
}

#[test]
fn doctor_format() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(
        dir.path(),
        DOCTOR_FILE,
        "version: 1\nsetup: {example: make}\nconfigs:\n  - name: default\n    config: {path: \"{fixtures}/a.xlsx\"}\ninvalid_configs:\n  - name: missing\n    config: {path: nope}\n    expect_message: nope\nread:\n  streams: [A]\n  expect_records: {A: 3}\n",
    );
    let mut s = load(&p).unwrap();
    s.substitute_fixtures(Path::new("/fx"));
    assert_eq!(s.format, Format::Doctor);
    assert_eq!(s.setup, Some(Setup::Example("make".into())));
    assert_eq!(s.main_config().unwrap()["path"], "/fx/a.xlsx");
    assert_eq!(s.invalid_configs[0].expect_message.as_deref(), Some("nope"));
    assert_eq!(s.expect_records["A"], 3);
    assert!(s.validate_schema);
}

#[test]
fn doctor_format_config_files_commands_env_and_timeout() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "c.json", r#"{"path": "{fixtures}/x"}"#);
    let p = write(
        dir.path(),
        DOCTOR_FILE,
        "version: 1\nsetup: {command: [touch, \"{fixtures}/ok\"]}\nconfigs: [{name: a, config_file: c.json}]\ninvalid_configs: [{name: b, config_file: c.json}]\nenv: {TZ: UTC}\ntimeout_seconds: 5\n",
    );
    let mut s = load(&p).unwrap();
    s.substitute_fixtures(Path::new("/fx"));
    assert_eq!(s.configs[0].config["path"], "/fx/x");
    assert_eq!(s.invalid_configs[0].config["path"], "/fx/x");
    assert_eq!(
        s.setup,
        Some(Setup::Command(vec!["touch".into(), "/fx/ok".into()]))
    );
    assert_eq!(s.env["TZ"], "UTC");
    assert_eq!(s.timeout, Duration::from_secs(5));
}

#[test]
fn schema_validation_is_on_without_a_read_section() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(
        dir.path(),
        DOCTOR_FILE,
        "version: 1\nconfigs: [{name: a, config: {}}]\n",
    );
    assert!(load(&p).unwrap().validate_schema);
}

#[test]
fn doctor_format_errors() {
    let cases = [
        (
            "version: 1\nconfigs: [{name: a, config: {}}]\nreed: {}\n",
            "reed",
        ),
        (
            "version: 2\nconfigs: [{name: a, config: {}}]\n",
            "version 2 is not supported",
        ),
        ("version: 1\nconfigs: []\n", "at least one valid config"),
        (
            "version: 1\nconfigs: [{name: a}]\n",
            "set `config` or `config_file`",
        ),
        (
            "version: 1\nconfigs: [{name: a, config: {}, config_file: x.json}]\n",
            "not both",
        ),
        (
            "version: 1\nconfigs: [{name: a, config_file: missing.json}]\n",
            "Cannot read config",
        ),
        (
            "version: 1\nconfigs: [{name: a, config_file: bad.json}]\n",
            "Invalid JSON",
        ),
        (
            "version: 1\nsetup: {}\nconfigs: [{name: a, config: {}}]\n",
            "exactly one of",
        ),
        (
            "version: 1\nsetup: {command: []}\nconfigs: [{name: a, config: {}}]\n",
            "exactly one of",
        ),
        (
            "version: 1\nsetup: {example: a, command: [b]}\nconfigs: [{name: a, config: {}}]\n",
            "exactly one of",
        ),
        (
            "version: 1\nconfigs: [{name: a, config: {}}]\ninvalid_configs: [{name: b}]\n",
            "invalid config b",
        ),
    ];
    for (text, want) in cases {
        let e = load_error(DOCTOR_FILE, text, &[("bad.json", "{")]);
        assert!(e.contains(want), "{text}: {e}");
    }
    assert!(load(Path::new("/no/such/doctor.yml"))
        .unwrap_err()
        .contains("Cannot read"));
}

#[test]
fn acceptance_format() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "config.json",
        r#"{"path": "{fixtures}/a.xlsx"}"#,
    );
    write(dir.path(), "bad.json", r#"{"path": "nope"}"#);
    write(
        dir.path(),
        "catalog.json",
        r#"{"streams": [{"stream": {"name": "A"}}]}"#,
    );
    let p = write(
        dir.path(),
        ACCEPTANCE_FILE,
        "connector_image: x\nacceptance_tests:\n  connection:\n    tests:\n      - config_path: config.json\n        status: succeed\n      - config_path: bad.json\n        status: failed\n  basic_read:\n    tests:\n      - config_path: config.json\n        configured_catalog_path: catalog.json\n        empty_streams: [{name: B}]\n",
    );
    let s = load(&p).unwrap();
    assert_eq!(s.format, Format::Acceptance);
    assert_eq!(s.configs.len(), 1);
    assert_eq!(s.invalid_configs.len(), 1);
    assert_eq!(s.streams, Some(vec!["A".to_string()]));
    assert_eq!(s.empty_streams, vec!["B".to_string()]);
}

#[test]
fn acceptance_format_accepts_what_the_official_loader_accepts() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "c.json", "{}");
    write(dir.path(), "bad.json", r#"{"x": 1}"#);
    let p = write(
        dir.path(),
        ACCEPTANCE_FILE,
        r#"
acceptance_tests:
  spec:
    tests:
      - spec_path: spec.json
        backward_compatibility_tests_config: {}
        deployment_mode: oss
  connection:
    tests:
      - config_path: c.json
        deployment_mode: oss
      - config_path: bad.json
        status: exception
      - config_path: bad.json
        status: failed
  discovery:
    tests:
      - config_dict: {}
        backward_compatibility_tests_config: {}
  basic_read:
    bypass_reason: none
    tests:
      - config_path: c.json
        empty_streams: [{bypass_reason: no name}]
        validate_schema: false
        expect_trace_message_on_failure: true
        validate_state_messages: true
        client_container_config: {}
  full_refresh:
    bypass_reason: no tests here
  incremental:
    tests:
      - config_path: c.json
        future_state: {}
"#,
    );
    let s = load(&p).unwrap();
    assert_eq!(s.configs.len(), 1, "duplicates are merged");
    assert_eq!(s.invalid_configs.len(), 1);
    assert!(!s.validate_schema);
    assert!(s.empty_streams.is_empty());
    assert_eq!(s.streams, None);
}

#[test]
fn acceptance_format_errors() {
    let files = [("c.json", "{}"), ("c2.json", r#"{"b": 1}"#)];
    let cases = [
        ("connector_image: x\n", "missing `acceptance_tests`"),
        ("acceptance_tests:\n  connections: {tests: []}\n", "unknown section `connections`"),
        ("acceptance_tests:\n  connection: {tests: [1]}\n", "not a mapping"),
        ("acceptance_tests:\n  connection: {tests: [{config_path: nope.json}]}\n", "Cannot read config"),
        ("acceptance_tests:\n  connection: {tests: [{config_path: c.json, status: fail}]}\n", "has status `fail`"),
        ("acceptance_tests:\n  connection: {tests: [{config_path: c.json, status: failed}]}\n", "no config with status succeed"),
        ("acceptance_tests:\n  basic_read: {tests: [{config_path: c.json, configured_catalog_path: nope.json}]}\n", "Cannot read config"),
        ("acceptance_tests:\n  basic_read: {tests: [{config_path: c.json, timeout_seconds: 10}]}\n", "timeout_seconds"),
    ];
    for (text, want) in cases {
        let e = load_error(ACCEPTANCE_FILE, text, &files);
        assert!(e.contains(want), "{text}: {e}");
    }
}

#[test]
fn finding_the_file() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(find(dir.path(), None), None);
    write(dir.path(), ACCEPTANCE_FILE, "");
    assert_eq!(
        find(dir.path(), None),
        Some(dir.path().join(ACCEPTANCE_FILE))
    );
    assert_eq!(find(dir.path(), Some(Format::Doctor)), None);
    write(dir.path(), DOCTOR_FILE, "");
    assert_eq!(find(dir.path(), None), Some(dir.path().join(DOCTOR_FILE)));
    assert_eq!(
        find(dir.path(), Some(Format::Acceptance)),
        Some(dir.path().join(ACCEPTANCE_FILE))
    );
}
