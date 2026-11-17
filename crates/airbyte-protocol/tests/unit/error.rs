//! `ConnectorError`.

use std::io;

use airbyte_protocol::*;

#[test]
fn a_write_error_becomes_a_system_error() {
    let error = ConnectorError::from(io::Error::new(io::ErrorKind::BrokenPipe, "closed"));
    assert_eq!(error.failure_type, FailureType::SystemError);
    assert_eq!(error.message, "Cannot write output: closed");
}

#[test]
fn config_and_system_errors_carry_their_failure_type() {
    let config = ConnectorError::config("header_row starts at 1");
    assert_eq!(config.failure_type, FailureType::ConfigError);
    assert_eq!(config.message, "header_row starts at 1");
    let system = ConnectorError::system(String::from("Cannot read sheet"));
    assert_eq!(system.failure_type, FailureType::SystemError);
    assert_eq!(system.message, "Cannot read sheet");
}
