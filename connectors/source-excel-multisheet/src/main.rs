//! Airbyte source for Excel workbooks with several sheets. The shared runner parses the command.

use std::process::ExitCode;

use source_excel_multisheet::commands::ExcelSource;

fn main() -> ExitCode {
    airbyte_protocol::run(
        &ExcelSource,
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
    )
}
