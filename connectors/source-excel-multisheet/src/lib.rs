//! Airbyte source for Excel workbooks with several sheets: one stream per sheet, with the column
//! names from a header row that can be below a title.
//!
//! - [`commands`]: `spec`, `check`, `discover` and `read`, run by the `airbyte-protocol` runner.
//! - [`spec`]: the config and its JSON Schema.
//! - [`client`]: reading the workbook cell by cell.
//! - [`streams`]: sheets as streams, rows as records.

pub mod client;
pub mod commands;
pub mod spec;
pub mod streams;
