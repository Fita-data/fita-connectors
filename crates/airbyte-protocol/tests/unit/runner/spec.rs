//! `spec`.

use std::process::ExitCode;

use airbyte_protocol::*;

use crate::support::*;

#[test]
fn spec_writes_the_schema_of_the_source() {
    let (code, messages) = run_source(&Plain, &["spec"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(only(&messages), &AirbyteMessage::spec(Plain.spec()));
}

#[test]
fn spec_carries_the_documentation_url_of_the_source() {
    let (_, messages) = run_source(&Fake, &["spec"]);
    let AirbyteMessage::Spec { spec } = only(&messages) else {
        panic!("not a SPEC message: {messages:?}");
    };
    assert_eq!(spec.documentation_url, Fake.documentation_url());
    assert!(spec.documentation_url.is_some());
}
