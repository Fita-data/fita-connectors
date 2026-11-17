//! `read`: loading the catalog and state, and failures during the read.

use std::process::ExitCode;

use airbyte_protocol::*;
use serde_json::json;

use crate::support::*;

#[test]
fn read_passes_the_catalog_and_the_state_of_each_stream() {
    let files = Files::new();
    let config = files.write("config.json", "{}");
    let catalog = files.catalog(&["users", "orders", "notes"]);
    let state = files.write(
        "state.json",
        &json!([
            {"type": "STREAM", "stream": {"stream_descriptor": {"name": "users"}, "stream_state": {"offset": 4}}},
            {"type": "STREAM", "stream": {"stream_descriptor": {"name": "notes"}}},
            {"type": "GLOBAL", "global": {"shared_state": {"lsn": 9}}}
        ])
        .to_string(),
    );
    let (code, messages) = run_source(
        &Fake,
        &[
            "read",
            "--config",
            &config,
            "--catalog",
            &catalog,
            "--state",
            &state,
        ],
    );
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(
        record_data(&messages),
        [
            ("users".to_string(), json!({"state": {"offset": 4}})),
            ("orders".to_string(), json!({"state": null})),
            ("notes".to_string(), json!({"state": null})),
        ]
    );
}

#[test]
fn read_without_a_state_or_with_a_legacy_one_starts_from_the_beginning() {
    let files = Files::new();
    let config = files.write("config.json", "{}");
    let catalog = files.catalog(&["users"]);
    let legacy = files.write("legacy.json", r#"{"users": {"offset": 4}}"#);
    let empty = files.write("empty.json", "[]");
    let base = ["read", "--config", &config, "--catalog", &catalog];
    for extra in [vec![], vec!["--state", &legacy], vec!["--state", &empty]] {
        let args: Vec<&str> = base.iter().copied().chain(extra).collect();
        let (code, messages) = run_source(&Fake, &args);
        assert_eq!(code, ExitCode::SUCCESS, "{args:?}");
        assert_eq!(
            record_data(&messages),
            [("users".to_string(), json!({"state": null}))]
        );
    }
}

#[test]
fn read_input_problems_are_config_errors() {
    let files = Files::new();
    let good_config = files.write("config.json", "{}");
    let good_catalog = files.catalog(&["users"]);
    let none = files.path("none.json");
    let not_json = files.write("not-json.json", "[");
    let text = files.write("text.json", r#""last_row""#);
    let cases: Vec<([&str; 2], Option<&str>, &str)> = vec![
        ([&none, &good_catalog], None, "Cannot read config file"),
        ([&good_config, &none], None, "Cannot read catalog file"),
        ([&good_config, &not_json], None, "Invalid catalog: "),
        (
            [&good_config, &good_catalog],
            Some(&none),
            "Cannot read state file",
        ),
        (
            [&good_config, &good_catalog],
            Some(&not_json),
            "Invalid state: ",
        ),
        (
            [&good_config, &good_catalog],
            Some(&text),
            "Invalid state: invalid type: string",
        ),
    ];
    for ([config, catalog], state, expected) in cases {
        let mut args = vec!["read", "--config", config, "--catalog", catalog];
        args.extend(state.iter().flat_map(|s| ["--state", s]));
        let (code, messages) = run_source(&Fake, &args);
        assert_eq!(code, ExitCode::FAILURE, "{expected}");
        let error = last_error(&messages);
        assert_eq!(error.failure_type, Some(FailureType::ConfigError));
        assert!(error.message.starts_with(expected), "{}", error.message);
        assert!(record_data(&messages).is_empty());
    }
}

#[test]
fn a_read_error_after_records_ends_with_a_trace() {
    let files = Files::new();
    let config = files.write("config.json", r#"{"fail": "read"}"#);
    let catalog = files.catalog(&["users", "orders"]);
    let (code, messages) = run_source(&Fake, &["read", "--config", &config, "--catalog", &catalog]);
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(record_data(&messages)[0].0, "users");
    let error = last_error(&messages);
    assert_eq!(error.failure_type, Some(FailureType::SystemError));
    assert_eq!(error.message, "read broke");
}
