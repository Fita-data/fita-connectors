//! Runs the binary against a small workbook built here with synthetic data. The testkit checks
//! that every stdout line is a valid Airbyte message.

use std::ops::Deref;
use std::path::PathBuf;

use airbyte_protocol::{AirbyteMessage, FailureType, Status};
use airbyte_testkit::{Connector, Output, Workdir};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
use serde_json::{json, Value};

const PRODUCT_ROWS: u32 = 2_500;

fn connector() -> Connector {
    Connector::new(env!("CARGO_BIN_EXE_source-excel-multisheet"))
}

/// The workbook in a [`Workdir`], which also writes configs, catalogs and states next to it.
struct Fixture {
    work: Workdir,
}

impl Deref for Fixture {
    type Target = Workdir;

    fn deref(&self) -> &Workdir {
        &self.work
    }
}

impl Fixture {
    /// Workbook with three sheets. Column names are in row 3 of each one, with a title above.
    fn new() -> Self {
        let work = Workdir::new();
        let mut book = Workbook::new();
        let date = Format::new().set_num_format("yyyy-mm-dd");
        let datetime = Format::new().set_num_format("yyyy-mm-dd hh:mm:ss");

        let customers = book.add_worksheet().set_name("Customers").unwrap();
        customers
            .write(0, 0, "Customer list, synthetic test data")
            .unwrap();
        let header = [
            "Id", "Name", "Email", "Active", "Since", "Balance", "", "Name",
        ];
        for (col, name) in header.iter().enumerate() {
            if !name.is_empty() {
                customers.write(2, col as u16, *name).unwrap();
            }
        }
        let rows = [
            (1, "Example Trading One", "one@example.test", true, 150.25),
            (2, "Sample Goods Two", "two@example.test", false, -20.0),
            (3, "Demo Supplies Three", "three@example.test", true, 0.5),
        ];
        for (i, (id, name, email, active, balance)) in rows.iter().enumerate() {
            let r = 3 + i as u32;
            customers.write(r, 0, *id).unwrap();
            customers.write(r, 1, *name).unwrap();
            customers.write(r, 2, *email).unwrap();
            customers.write_boolean(r, 3, *active).unwrap();
            customers
                .write_datetime_with_format(
                    r,
                    4,
                    ExcelDateTime::from_ymd(2024, 1, 10 + i as u8).unwrap(),
                    &date,
                )
                .unwrap();
            customers.write(r, 5, *balance).unwrap();
            customers.write(r, 6, "extra").unwrap();
        }
        customers
            .write_datetime_with_format(
                3,
                7,
                ExcelDateTime::parse_from_str("2024-03-01 09:30:00").unwrap(),
                &datetime,
            )
            .unwrap();

        let products = book.add_worksheet().set_name("Products").unwrap();
        products.write(0, 0, "Product list, synthetic").unwrap();
        products.write(2, 0, "Code").unwrap();
        products.write(2, 1, "Description").unwrap();
        for i in 0..PRODUCT_ROWS {
            products.write(3 + i, 0, format!("P{:05}", i + 1)).unwrap();
            products
                .write(3 + i, 1, format!("Test product {}", i + 1))
                .unwrap();
        }

        let notes = book.add_worksheet().set_name("Notes").unwrap();
        notes.write(2, 0, "Note").unwrap();
        notes.write(3, 0, "not selected").unwrap();

        book.save(work.path("book.xlsx")).unwrap();
        Self { work }
    }

    fn config(&self, sheets: &[&str]) -> PathBuf {
        self.write_json(
            "config.json",
            &json!({
                "path": self.path("book.xlsx"),
                "sheets": sheets,
                "header_row": 3
            }),
        )
    }
}

/// The `last_row` of every state of `stream`, in order.
fn states(output: &Output, stream: &str) -> Vec<u64> {
    output
        .stream_states(stream)
        .iter()
        .map(|s| s["last_row"].as_u64().unwrap())
        .collect()
}

#[test]
fn spec() {
    let output = connector().spec();
    output.assert_success();
    let schema = &output.spec().connection_specification;
    assert_eq!(schema["required"], json!(["path"]));
    for field in ["path", "sheets", "header_row"] {
        assert!(schema["properties"][field].is_object(), "missing {field}");
    }
}

#[test]
fn check_succeeds() {
    let fx = Fixture::new();
    let config = fx.config(&["Customers", "Products"]);
    let output = connector().check(&config);
    output.assert_success();
    assert_eq!(output.connection_status().status, Status::Succeeded);
}

#[test]
fn check_fails_on_missing_file_and_sheet() {
    let fx = Fixture::new();
    let missing_file = fx.write_json("missing.json", &json!({"path": fx.path("nope.xlsx")}));
    let missing_sheet = fx.config(&["Customers", "Invoices"]);
    for (config, expected) in [(missing_file, "nope.xlsx"), (missing_sheet, "Invoices")] {
        let output = connector().check(&config);
        output.assert_success();
        let connection_status = output.connection_status();
        assert_eq!(connection_status.status, Status::Failed);
        assert!(connection_status
            .message
            .as_deref()
            .unwrap()
            .contains(expected));
    }
}

#[test]
fn discover_one_stream_per_sheet() {
    let fx = Fixture::new();
    let config = fx.config(&["Customers", "Products"]);
    let output = connector().discover(&config);
    output.assert_success();
    let catalog = output.catalog();
    let names: Vec<&str> = catalog.streams.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Customers", "Products"]);

    let customers = &catalog.streams[0];
    let properties = customers.json_schema["properties"].as_object().unwrap();
    let columns: Vec<&str> = properties.keys().map(String::as_str).collect();
    for column in [
        "_row", "Id", "Name", "Email", "Active", "Since", "Balance", "column_G", "Name_2",
    ] {
        assert!(columns.contains(&column), "missing {column} in {columns:?}");
    }
    assert_eq!(
        customers.source_defined_primary_key,
        Some(vec![vec!["_row".to_string()]])
    );
}

#[test]
fn discover_all_sheets_when_none_given() {
    let fx = Fixture::new();
    let config = fx.config(&[]);
    let output = connector().discover(&config);
    output.assert_success();
    assert_eq!(output.catalog().streams.len(), 3);
}

#[test]
fn read_emits_records_and_state() {
    let fx = Fixture::new();
    let config = fx.config(&["Customers", "Products"]);
    let catalog = fx.catalog(&["Customers", "Products"]);
    let output = connector().read(&config, &catalog, None);
    output.assert_success();

    let customers = output.records("Customers");
    assert_eq!(customers.len(), 3);
    assert_eq!(
        customers[0],
        json!({
            "_row": 4,
            "Id": 1,
            "Name": "Example Trading One",
            "Email": "one@example.test",
            "Active": true,
            "Since": "2024-01-10",
            "Balance": 150.25,
            "column_G": "extra",
            "Name_2": "2024-03-01T09:30:00"
        })
    );
    assert_eq!(customers[2]["Name_2"], Value::Null);
    assert_eq!(states(&output, "Customers"), [6]);

    let products = output.records("Products");
    assert_eq!(products.len(), PRODUCT_ROWS as usize);
    assert_eq!(products[0]["Code"], "P00001");
    // Header in row 3, so record n is in row n + 3.
    assert_eq!(states(&output, "Products"), [1_003, 2_003, 2_503]);

    // Each STATE comes right after the record it points to.
    for pair in output.messages.windows(2) {
        if let [AirbyteMessage::Record { record }, AirbyteMessage::State { state }] = pair {
            let stream_state = state.stream.as_ref().unwrap();
            assert_eq!(stream_state.stream_descriptor.name, record.stream);
            assert_eq!(
                stream_state.stream_state.as_ref().unwrap()["last_row"],
                record.data["_row"]
            );
        }
    }
    assert!(output.records("Notes").is_empty());
}

#[test]
fn read_resumes_from_state() {
    let fx = Fixture::new();
    let config = fx.config(&["Customers", "Products"]);
    let catalog = fx.catalog(&["Products"]);
    let state = fx.write_json(
        "state.json",
        &json!([{
            "type": "STREAM",
            "stream": {
                "stream_descriptor": {"name": "Products"},
                "stream_state": {"last_row": 2_003}
            }
        }]),
    );
    let output = connector().read(&config, &catalog, Some(&state));
    output.assert_success();
    let products = output.records("Products");
    assert_eq!(products.len(), 500);
    assert_eq!(products[0]["_row"], 2_004);
    assert_eq!(states(&output, "Products"), [2_503]);
}

#[test]
fn read_fails_with_trace_on_unknown_stream() {
    let fx = Fixture::new();
    let config = fx.config(&["Customers"]);
    let catalog = fx.catalog(&["Products"]);
    let output = connector().read(&config, &catalog, None);
    output.assert_failure();
    let error = output.trace_error();
    assert_eq!(error.failure_type, Some(FailureType::ConfigError));
    assert!(error.message.contains("Products"));
}

#[test]
fn wrong_header_row_is_a_config_error() {
    let fx = Fixture::new();
    let config = fx.write_json(
        "config.json",
        &json!({"path": fx.path("book.xlsx"), "sheets": ["Customers"], "header_row": 2}),
    );
    let output = connector().discover(&config);
    output.assert_failure();
    assert!(output.trace_error().message.contains("header_row"));
}

#[test]
fn a_file_that_is_not_a_workbook_fails_check() {
    let fx = Fixture::new();
    std::fs::write(fx.path("fake.xlsx"), "not a zip file").unwrap();
    let config = fx.write_json("fake.json", &json!({"path": fx.path("fake.xlsx")}));
    let output = connector().check(&config);
    output.assert_success();
    let connection_status = output.connection_status();
    assert_eq!(connection_status.status, Status::Failed);
    assert!(connection_status
        .message
        .as_deref()
        .unwrap()
        .contains("as an .xlsx workbook"));
}

/// Copies book.xlsx with the XML of the first sheet replaced.
fn with_broken_sheet(fx: &Fixture, xml: &str) -> PathBuf {
    use std::io::{Read, Write};
    let mut archive =
        zip::ZipArchive::new(std::fs::File::open(fx.path("book.xlsx")).unwrap()).unwrap();
    let target = fx.path("broken.xlsx");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&target).unwrap());
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "xl/worksheets/sheet1.xml" {
            data = xml.as_bytes().to_vec();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap();
    target
}

#[test]
fn a_broken_sheet_fails_the_read_with_a_system_error() {
    let fx = Fixture::new();
    let broken = with_broken_sheet(
        &fx,
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="3"><c r="A3" t="inlineStr"><is><t>Id</t></is></c></row><row r="4"><c r="A4"><v>1</v></c></row><row r="5"><c r="A5" t="b"><v>maybe</v></c></row></sheetData></worksheet>"#,
    );
    let config = fx.write_json(
        "broken.json",
        &json!({"path": broken, "sheets": ["Customers"], "header_row": 3}),
    );
    let catalog = fx.catalog(&["Customers"]);
    let output = connector().read(&config, &catalog, None);
    output.assert_failure();
    let error = output.trace_error();
    assert_eq!(error.failure_type, Some(FailureType::SystemError));
    assert!(
        error.message.contains("Cannot read sheet Customers"),
        "{}",
        error.message
    );
}

#[test]
fn rows_with_only_blank_cells_are_skipped() {
    let fx = Fixture::new();
    let mut book = Workbook::new();
    let bold = Format::new().set_bold();
    let sheet = book.add_worksheet().set_name("Blanks").unwrap();
    sheet.write(0, 0, "Value").unwrap();
    sheet.write(1, 0, 1).unwrap();
    sheet.write_blank(2, 0, &bold).unwrap();
    sheet.write_blank(2, 1, &bold).unwrap();
    sheet.write(3, 0, 2).unwrap();
    book.save(fx.path("blanks.xlsx")).unwrap();
    let config = fx.write_json("blanks.json", &json!({"path": fx.path("blanks.xlsx")}));
    let catalog = fx.catalog(&["Blanks"]);
    let output = connector().read(&config, &catalog, None);
    output.assert_success();
    let rows: Vec<Value> = output
        .records("Blanks")
        .iter()
        .map(|r| r["_row"].clone())
        .collect();
    assert_eq!(rows, [json!(2), json!(4)]);
}

#[test]
fn missing_and_invalid_inputs_are_config_errors() {
    let fx = Fixture::new();
    let good = fx.config(&["Customers"]);
    let none = fx.path("none.json");
    let zero = fx.write_json(
        "zero.json",
        &json!({"path": fx.path("book.xlsx"), "header_row": 0}),
    );
    let cases = [
        (connector().discover(&none), "Cannot read config file"),
        (connector().discover(&zero), "header_row starts at 1"),
        (
            connector().read(&good, &none, None),
            "Cannot read catalog file",
        ),
    ];
    for (output, expected) in cases {
        output.assert_failure();
        let error = output.trace_error();
        assert_eq!(error.failure_type, Some(FailureType::ConfigError));
        assert!(error.message.contains(expected), "{}", error.message);
    }
}

#[test]
fn resuming_on_a_checkpoint_boundary_emits_one_final_state() {
    let fx = Fixture::new();
    let config = fx.config(&["Products"]);
    let catalog = fx.catalog(&["Products"]);
    let state = fx.write_json(
        "state.json",
        &json!([{"type": "STREAM", "stream": {"stream_descriptor": {"name": "Products"}, "stream_state": {"last_row": 1_503}}}]),
    );
    let output = connector().read(&config, &catalog, Some(&state));
    output.assert_success();
    assert_eq!(output.records("Products").len(), 1_000);
    assert_eq!(states(&output, "Products"), [2_503]);
}

#[test]
fn a_closed_stdout_fails_the_read() {
    let fx = Fixture::new();
    let config = fx.config(&["Products"]);
    let catalog = fx.catalog(&["Products"]);
    assert!(!connector().read_with_closed_stdout(&config, &catalog));
}

#[test]
fn version_is_the_connectors() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_source-excel-multisheet"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{} {}\n", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_lists_the_commands_without_a_description() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_source-excel-multisheet"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(
        help.starts_with("Usage: source-excel-multisheet <COMMAND>"),
        "{help}"
    );
    for command in ["spec", "check", "discover", "read"] {
        assert!(help.contains(&format!("\n  {command} ")), "{help}");
    }
}
