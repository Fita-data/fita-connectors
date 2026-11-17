//! Protocol tests for connectors: run the connector binary like the Airbyte platform does and
//! check that every stdout line is a valid message.
//!
//! - [`Connector`]: runs `spec`, `check`, `discover` and `read` on a binary.
//! - [`Output`]: the parsed messages and exit status, with helpers to pick messages out.
//! - [`Workdir`]: a temporary directory for configs, catalogs and states.
//!
//! ```no_run
//! use airbyte_testkit::{Connector, Workdir};
//! use serde_json::json;
//!
//! // In a connector's tests: Connector::new(env!("CARGO_BIN_EXE_source-<name>"))
//! let connector = Connector::new("target/debug/source-example");
//! let work = Workdir::new();
//! let config = work.write_json("config.json", &json!({"path": "book.xlsx"}));
//! let output = connector.check(&config);
//! output.assert_success();
//! assert!(output.connection_status().message.is_none());
//! ```

mod connector;
mod output;
mod workdir;

pub use connector::Connector;
pub use output::{parse_stdout, Output};
pub use workdir::{configured_catalog, Workdir};
