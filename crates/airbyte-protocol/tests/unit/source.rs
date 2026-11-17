//! The defaults of the `Source` trait.

use std::process::ExitCode;

use airbyte_protocol::*;
use serde_json::json;

use crate::support::*;

#[test]
fn the_default_validate_accepts_every_config() {
    let files = Files::new();
    let config = files.write("config.json", r#"{"fail": "validate"}"#);
    let catalog = files.catalog(&["users"]);
    for args in [
        vec!["check", "--config", &config],
        vec!["discover", "--config", &config],
        vec!["read", "--config", &config, "--catalog", &catalog],
    ] {
        let (code, messages) = run_source(&Plain, &args);
        assert_eq!(code, ExitCode::SUCCESS, "{args:?}");
        assert!(
            !messages
                .iter()
                .any(|m| matches!(m, AirbyteMessage::Trace { .. })),
            "{messages:?}"
        );
    }
    let (code, messages) = run_source(&Plain, &["spec"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(only(&messages), &AirbyteMessage::spec(json!({})));
}
