//! The error every source command returns: what the user should do, and how Airbyte should treat
//! it. The runner turns it into a TRACE message, or a FAILED status for `check`.

use crate::FailureType;

#[derive(Debug)]
pub struct ConnectorError {
    pub failure_type: FailureType,
    pub message: String,
}

impl ConnectorError {
    /// A problem with the config, that the user can fix.
    pub fn config(message: impl Into<String>) -> Self {
        Self {
            failure_type: FailureType::ConfigError,
            message: message.into(),
        }
    }

    /// A problem in the connector or the source.
    pub fn system(message: impl Into<String>) -> Self {
        Self {
            failure_type: FailureType::SystemError,
            message: message.into(),
        }
    }
}

impl From<std::io::Error> for ConnectorError {
    fn from(e: std::io::Error) -> Self {
        Self::system(format!("Cannot write output: {e}"))
    }
}
