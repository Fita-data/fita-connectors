//! The four connector commands, for the runner of `airbyte-protocol`. It loads the config, catalog
//! and state, and turns errors into TRACE messages or a FAILED status.

use std::io::Write;

use airbyte_protocol::{
    AirbyteMessage, AirbyteStream, ConfiguredAirbyteCatalog, ConnectorError, LogLevel,
    MessageWriter, Source, StreamStates,
};
use serde_json::Value;

use crate::client::Workbook;
use crate::spec::{self, Config};
use crate::streams;

pub struct ExcelSource;

impl Source for ExcelSource {
    type Config = Config;

    /// `spec`: the JSON Schema of the config.
    fn spec(&self) -> Value {
        spec::connection_specification()
    }

    fn documentation_url(&self) -> Option<String> {
        Some(spec::DOCUMENTATION_URL.to_string())
    }

    fn validate(&self, config: &Config) -> Result<(), ConnectorError> {
        config.validate()
    }

    /// `check`: the workbook opens and every selected sheet has its header row.
    fn check(&self, config: &Config) -> Result<(), ConnectorError> {
        let mut workbook = Workbook::open(&config.path)?;
        for sheet in workbook.select_sheets(&config.sheets)? {
            let mut rows = workbook.rows(&sheet)?;
            streams::read_header(&mut rows, &sheet, config.header_row)?;
        }
        Ok(())
    }

    /// `discover`: one stream per selected sheet.
    fn discover(&self, config: &Config) -> Result<Vec<AirbyteStream>, ConnectorError> {
        let mut workbook = Workbook::open(&config.path)?;
        let mut streams = Vec::new();
        for sheet in workbook.select_sheets(&config.sheets)? {
            streams.push(streams::discover_stream(
                &mut workbook,
                &sheet,
                config.header_row,
            )?);
        }
        Ok(streams)
    }

    /// `read`: the records of the configured streams, resuming after the rows in `state`.
    fn read<W: Write>(
        &self,
        config: &Config,
        catalog: &ConfiguredAirbyteCatalog,
        state: &StreamStates,
        out: &mut MessageWriter<W>,
    ) -> Result<(), ConnectorError> {
        let mut workbook = Workbook::open(&config.path)?;
        let sheets = workbook.select_sheets(&config.sheets)?;
        for configured in &catalog.streams {
            let sheet = &configured.stream.name;
            if !sheets.contains(sheet) {
                return Err(ConnectorError::config(format!(
                    "Stream {sheet} is in the catalog but not in the configured sheets. Run discover again"
                )));
            }
            let start_after = last_row(state, sheet);
            out.write(&AirbyteMessage::log(
                LogLevel::Info,
                format!("Reading sheet {sheet} after row {start_after}"),
            ))?;
            let count =
                streams::read_stream(&mut workbook, sheet, config.header_row, start_after, out)?;
            out.write(&AirbyteMessage::log(
                LogLevel::Info,
                format!("Read {count} records from sheet {sheet}"),
            ))?;
        }
        Ok(())
    }
}

/// Last emitted row of `sheet`, from the state Airbyte passes back. 0 when there is none, or
/// when the previous read reached the end of the sheet: a new full refresh reads it all again.
fn last_row(state: &StreamStates, sheet: &str) -> u32 {
    let state = state.get(sheet);
    if state.and_then(|s| s.get(streams::COMPLETE)) == Some(&Value::Bool(true)) {
        return 0;
    }
    state
        .and_then(|s| s.get("last_row"))
        .and_then(Value::as_u64)
        .and_then(|row| u32::try_from(row).ok())
        .unwrap_or(0)
}
