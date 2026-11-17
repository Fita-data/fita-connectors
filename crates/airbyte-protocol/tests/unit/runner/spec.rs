//! `spec`.

use std::process::ExitCode;

use airbyte_protocol::*;

use crate::support::*;

#[test]
fn spec_writes_the_schema_of_the_source() {
    let (code, messages) = run_source(&Fake, &["spec"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(only(&messages), &AirbyteMessage::spec(Fake.spec()));
}
