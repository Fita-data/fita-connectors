//! Running a connector program. The connectors here are small `sh` scripts: `$0` is the script
//! name and the command line follows, as for a real connector binary.
#![cfg(unix)]

use std::path::Path;

use airbyte_protocol::{AirbyteMessage, LogLevel};
use airbyte_testkit::{Connector, Workdir};
use serde_json::json;

/// Writes its arguments as one LOG message and a line on stderr.
const ECHO: &str =
    r#"printf '{"type":"LOG","log":{"level":"INFO","message":"%s"}}\n' "$*"; echo "on stderr" >&2"#;

fn script(body: &str) -> Connector {
    Connector::new("sh").with_args(["-c", body, "connector"])
}

/// The message of the single LOG line the ECHO script writes.
fn echoed(connector_output: &airbyte_testkit::Output) -> String {
    match connector_output.messages.as_slice() {
        [AirbyteMessage::Log { log }] => {
            assert_eq!(log.level, LogLevel::Info);
            log.message.clone()
        }
        other => panic!("expected one LOG, got {other:?}"),
    }
}

#[test]
fn each_command_passes_its_arguments() {
    let work = Workdir::new();
    let config = work.write_json("config.json", &json!({}));
    let catalog = work.catalog(&["users"]);
    let state = work.write_json("state.json", &json!([]));
    let (config_s, catalog_s, state_s) = (
        config.display().to_string(),
        catalog.display().to_string(),
        state.display().to_string(),
    );
    let connector = script(ECHO);
    let cases = [
        (connector.spec(), "spec".to_string()),
        (
            connector.check(&config),
            format!("check --config {config_s}"),
        ),
        (
            connector.discover(&config),
            format!("discover --config {config_s}"),
        ),
        (
            connector.read(&config, &catalog, None),
            format!("read --config {config_s} --catalog {catalog_s}"),
        ),
        (
            connector.read(&config, &catalog, Some(&state)),
            format!("read --config {config_s} --catalog {catalog_s} --state {state_s}"),
        ),
        (
            connector.run(["--version", "extra"]),
            "--version extra".to_string(),
        ),
    ];
    for (output, expected) in cases {
        output.assert_success();
        assert_eq!(echoed(&output), expected);
        assert_eq!(output.stderr, "on stderr\n");
    }
}

#[test]
fn leading_args_come_before_the_command() {
    let connector = Connector::new("sh")
        .with_args(["-c"])
        .with_args([ECHO.to_string(), "connector".to_string()]);
    assert_eq!(echoed(&connector.spec()), "spec");
}

#[test]
fn a_failing_exit_status_is_reported() {
    let output = script(&format!("{ECHO}; exit 3")).spec();
    output.assert_failure();
    assert_eq!(echoed(&output), "spec");
}

#[test]
#[should_panic(expected = "not JSON: starting")]
fn plain_text_on_stdout_fails_the_test() {
    script("echo starting").spec();
}

#[test]
#[should_panic(expected = "stdout is UTF-8")]
fn stdout_that_is_not_utf8_fails_the_test() {
    script(r"printf '\377\n'").spec();
}

#[test]
#[should_panic(expected = "cannot start /no/such/connector")]
fn a_missing_program_fails_the_test() {
    Connector::new("/no/such/connector").spec();
}

#[test]
fn closed_stdout_tells_whether_the_connector_noticed() {
    let (config, catalog) = (Path::new("config.json"), Path::new("catalog.json"));
    let keeps_writing = script(
        r#"while printf '{"type":"LOG","log":{"level":"INFO","message":"x"}}\n'; do :; done; exit 1"#,
    );
    assert!(!keeps_writing.read_with_closed_stdout(config, catalog));
    let writes_nothing = script("exit 0");
    assert!(writes_nothing.read_with_closed_stdout(config, catalog));
}

#[test]
#[should_panic(expected = "cannot start /no/such/connector")]
fn closed_stdout_with_a_missing_program_fails_the_test() {
    Connector::new("/no/such/connector")
        .read_with_closed_stdout(Path::new("config.json"), Path::new("catalog.json"));
}
