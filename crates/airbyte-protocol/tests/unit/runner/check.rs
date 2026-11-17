//! `check`: every problem is a FAILED status, and the command succeeds.

use std::process::ExitCode;

use airbyte_protocol::*;

use crate::support::*;

#[test]
fn check_succeeds_with_a_valid_config() {
    let files = Files::new();
    let config = files.write("config.json", "{}");
    let (code, messages) = run_source(&Fake, &["check", "--config", &config]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(only(&messages), &AirbyteMessage::connection_succeeded());
}

#[test]
fn check_reports_every_failure_as_a_failed_status() {
    let files = Files::new();
    let cases = [
        (files.path("none.json"), "Cannot read config file"),
        (files.write("bad.json", "{"), "Invalid config: "),
        (
            files.write("validate.json", r#"{"fail": "validate"}"#),
            "fail must not be validate",
        ),
        (
            files.write("check.json", r#"{"fail": "check"}"#),
            "the fake source is not reachable",
        ),
    ];
    for (config, expected) in cases {
        let (code, messages) = run_source(&Fake, &["check", "--config", &config]);
        assert_eq!(code, ExitCode::SUCCESS, "{expected}");
        let AirbyteMessage::ConnectionStatus { connection_status } = only(&messages) else {
            panic!("expected a CONNECTION_STATUS, got {messages:?}");
        };
        assert_eq!(connection_status.status, Status::Failed);
        let message = connection_status.message.as_deref().unwrap();
        assert!(message.contains(expected), "{message}");
    }
}
