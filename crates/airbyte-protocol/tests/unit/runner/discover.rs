//! `discover`.

use std::process::ExitCode;

use airbyte_protocol::*;

use crate::support::*;

#[test]
fn discover_writes_the_catalog() {
    let files = Files::new();
    let config = files.write("config.json", "{}");
    let (code, messages) = run_source(&Fake, &["discover", "--config", &config]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(
        only(&messages),
        &AirbyteMessage::catalog(vec![stream("users")])
    );
}

#[test]
fn discover_failures_end_with_a_trace_and_fail() {
    let files = Files::new();
    let cases = [
        (
            files.path("none.json"),
            FailureType::ConfigError,
            "Cannot read config file",
        ),
        (
            files.write("validate.json", r#"{"fail": "validate"}"#),
            FailureType::ConfigError,
            "fail must not be validate",
        ),
        (
            files.write("discover.json", r#"{"fail": "discover"}"#),
            FailureType::SystemError,
            "discover broke",
        ),
    ];
    for (config, failure, expected) in cases {
        let (code, messages) = run_source(&Fake, &["discover", "--config", &config]);
        assert_eq!(code, ExitCode::FAILURE, "{expected}");
        let error = last_error(&messages);
        assert_eq!(error.failure_type, Some(failure));
        assert!(error.message.contains(expected), "{}", error.message);
    }
}
