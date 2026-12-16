//! One stream per sheet: column names from the header row, one record per data row.

use std::collections::{HashMap, HashSet};
use std::io::Write;

use airbyte_protocol::{
    AirbyteMessage, AirbyteStream, ConnectorError, MessageWriter, StreamStatus, SyncMode,
};
use serde_json::{json, Map, Value};

use crate::client::{RowReader, Workbook};

/// Field that holds the Excel row number. It is the primary key and the resume cursor.
pub const ROW_FIELD: &str = "_row";
pub const STATE_EVERY: u64 = 1_000;
/// Key of the final state of a read that reached the end of the sheet. The next read starts
/// from the first row again, so a full refresh never skips rows. The name is the one the
/// Airbyte CDK uses.
pub const COMPLETE: &str = "__ab_full_refresh_sync_complete";

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub index: u32,
    pub name: String,
}

/// Reads rows until the header row and returns its columns.
pub fn read_header(
    rows: &mut RowReader<'_>,
    sheet: &str,
    header_row: u32,
) -> Result<Vec<Column>, ConnectorError> {
    while let Some(row) = rows.next_row()? {
        if row.number < header_row {
            continue;
        }
        if row.number == header_row {
            return Ok(columns(&row.cells));
        }
        break;
    }
    Err(ConnectorError::config(format!(
        "Sheet {sheet} has no column names in row {header_row}. Check header_row in the config"
    )))
}

/// Column names from header cells. Blank headers become `column_<letter>`, repeated ones get `_2`, `_3`.
pub fn columns(cells: &[(u32, Value)]) -> Vec<Column> {
    let mut used: HashSet<String> = HashSet::from([ROW_FIELD.to_string()]);
    let mut out = Vec::new();
    let by_index: HashMap<u32, &Value> = cells.iter().map(|(i, v)| (*i, v)).collect();
    let last = cells.iter().map(|(i, _)| *i).max();
    for index in 0..=last.unwrap_or(0) {
        if last.is_none() {
            break;
        }
        let base = match by_index.get(&index) {
            Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_string(),
            Some(Value::String(_)) | None => format!("column_{}", column_letter(index)),
            Some(other) => other.to_string(),
        };
        let mut name = base.clone();
        let mut n = 2;
        while !used.insert(name.clone()) {
            name = format!("{base}_{n}");
            n += 1;
        }
        out.push(Column { index, name });
    }
    out
}

pub fn column_letter(mut index: u32) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

pub fn json_schema(columns: &[Column]) -> Value {
    let mut properties = Map::new();
    properties.insert(ROW_FIELD.into(), json!({"type": "integer"}));
    for column in columns {
        properties.insert(
            column.name.clone(),
            json!({"type": ["null", "string", "number", "boolean"]}),
        );
    }
    json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "type": "object",
        "properties": properties
    })
}

pub fn discover_stream(
    workbook: &mut Workbook,
    sheet: &str,
    header_row: u32,
) -> Result<AirbyteStream, ConnectorError> {
    let mut rows = workbook.rows(sheet)?;
    let columns = read_header(&mut rows, sheet, header_row)?;
    Ok(AirbyteStream {
        name: sheet.to_string(),
        json_schema: json_schema(&columns),
        supported_sync_modes: vec![SyncMode::FullRefresh],
        source_defined_primary_key: Some(vec![vec![ROW_FIELD.to_string()]]),
        namespace: None,
        source_defined_cursor: Some(true),
        is_resumable: Some(true),
    })
}

/// Emits one record per data row after `start_after` (an Excel row number), with a STATE every
/// [`STATE_EVERY`] records and a final one marked [`COMPLETE`]. Each state counts the records
/// since the previous one, and STREAM_STATUS traces go before the first record and after the
/// last state. Returns the number of records.
pub fn read_stream<W: Write>(
    workbook: &mut Workbook,
    sheet: &str,
    header_row: u32,
    start_after: u32,
    out: &mut MessageWriter<W>,
) -> Result<u64, ConnectorError> {
    let mut rows = workbook.rows(sheet)?;
    let columns = read_header(&mut rows, sheet, header_row)?;
    out.write(&AirbyteMessage::stream_status(sheet, StreamStatus::Started))?;
    out.write(&AirbyteMessage::stream_status(sheet, StreamStatus::Running))?;
    let mut count = 0;
    let mut since_state = 0;
    let mut last_row = start_after.max(header_row);
    while let Some(row) = rows.next_row()? {
        if row.number <= last_row {
            continue;
        }
        // The checkpoint of a full batch goes out when another row follows: at the end of the
        // sheet the final state takes its place, so a read never ends with two states.
        if since_state == STATE_EVERY {
            out.write(&state(sheet, last_row, since_state))?;
            since_state = 0;
        }
        let mut values: HashMap<u32, Value> = row.cells.into_iter().collect();
        let mut data = Map::new();
        data.insert(ROW_FIELD.into(), Value::from(row.number));
        for column in &columns {
            let value = values.remove(&column.index).unwrap_or(Value::Null);
            data.insert(column.name.clone(), value);
        }
        out.write(&AirbyteMessage::record(sheet, Value::Object(data)))?;
        last_row = row.number;
        count += 1;
        since_state += 1;
    }
    out.write(&final_state(sheet, last_row, since_state))?;
    out.write(&AirbyteMessage::stream_status(
        sheet,
        StreamStatus::Complete,
    ))?;
    Ok(count)
}

/// A checkpoint after `last_row`, counting the `records` emitted since the previous state.
pub fn state(sheet: &str, last_row: u32, records: u64) -> AirbyteMessage {
    AirbyteMessage::stream_state_with_count(sheet, json!({ "last_row": last_row }), records)
}

/// The state at the end of the sheet: the next read starts again from the first row.
pub fn final_state(sheet: &str, last_row: u32, records: u64) -> AirbyteMessage {
    AirbyteMessage::stream_state_with_count(
        sheet,
        json!({ "last_row": last_row, COMPLETE: true }),
        records,
    )
}
