//! What the Airbyte platform expects from a full refresh read: every sync reads everything,
//! a failed attempt resumes, streams report their status and states count their records.

use std::path::Path;
use std::process::Command;

use rust_xlsxwriter::Workbook;
use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_source-excel-multisheet");
const ROWS: u32 = 2_500;

/// One sheet, Items, with a header in row 1 and 2,500 synthetic rows.
fn workbook(dir: &Path) {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet().set_name("Items").unwrap();
    sheet.write(0, 0, "Id").unwrap();
    sheet.write(0, 1, "Name").unwrap();
    for i in 0..ROWS {
        sheet.write(i + 1, 0, i as f64).unwrap();
        sheet.write(i + 1, 1, format!("Item {i}")).unwrap();
    }
    book.save(dir.join("book.xlsx")).unwrap();
}

fn run(dir: &Path, args: &[&str], state: Option<&Value>) -> Vec<Value> {
    std::fs::write(
        dir.join("c.json"),
        json!({"path": dir.join("book.xlsx")}).to_string(),
    )
    .unwrap();
    let catalog = json!({"streams": [{
        "stream": {"name": "Items", "json_schema": {}, "supported_sync_modes": ["full_refresh"]},
        "sync_mode": "full_refresh",
        "destination_sync_mode": "overwrite"
    }]});
    std::fs::write(dir.join("k.json"), catalog.to_string()).unwrap();
    let mut cmd = Command::new(BIN);
    cmd.args(args).current_dir(dir);
    if args != ["spec"] {
        cmd.args(["--config", "c.json"]);
    }
    if args == ["read"] {
        cmd.args(["--catalog", "k.json"]);
    }
    if let Some(s) = state {
        std::fs::write(dir.join("s.json"), s.to_string()).unwrap();
        cmd.args(["--state", "s.json"]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn records(msgs: &[Value]) -> usize {
    msgs.iter().filter(|m| m["type"] == "RECORD").count()
}

fn states(msgs: &[Value]) -> Vec<&Value> {
    msgs.iter().filter(|m| m["type"] == "STATE").collect()
}

fn as_input(state: &Value) -> Value {
    json!([state["state"]])
}

#[test]
fn the_next_full_refresh_reads_everything_again() {
    let d = tempfile::TempDir::new().unwrap();
    workbook(d.path());
    let first = run(d.path(), &["read"], None);
    assert_eq!(records(&first), ROWS as usize);
    let last = *states(&first).last().unwrap();
    let next = run(d.path(), &["read"], Some(&as_input(last)));
    assert_eq!(
        records(&next),
        ROWS as usize,
        "a finished full refresh must not skip rows"
    );
}

#[test]
fn a_failed_attempt_resumes_after_its_last_checkpoint() {
    let d = tempfile::TempDir::new().unwrap();
    workbook(d.path());
    let first = run(d.path(), &["read"], None);
    let checkpoint = states(&first)[0];
    let resumed = run(d.path(), &["read"], Some(&as_input(checkpoint)));
    assert_eq!(records(&resumed), 1_500);
}

#[test]
fn states_count_the_records_since_the_previous_state() {
    let d = tempfile::TempDir::new().unwrap();
    workbook(d.path());
    let counts: Vec<f64> = states(&run(d.path(), &["read"], None))
        .iter()
        .map(|s| s["state"]["sourceStats"]["recordCount"].as_f64().unwrap())
        .collect();
    assert_eq!(counts, [1_000.0, 1_000.0, 500.0]);
}

#[test]
fn streams_report_started_then_complete() {
    let d = tempfile::TempDir::new().unwrap();
    workbook(d.path());
    let msgs = run(d.path(), &["read"], None);
    let statuses: Vec<(usize, &str)> = msgs
        .iter()
        .enumerate()
        .filter(|(_, m)| m["type"] == "TRACE" && m["trace"]["type"] == "STREAM_STATUS")
        .map(|(i, m)| (i, m["trace"]["stream_status"]["status"].as_str().unwrap()))
        .collect();
    let first_record = msgs.iter().position(|m| m["type"] == "RECORD").unwrap();
    let last_state = msgs.iter().rposition(|m| m["type"] == "STATE").unwrap();
    let started = statuses.iter().find(|(_, s)| *s == "STARTED").unwrap().0;
    let complete = statuses.iter().find(|(_, s)| *s == "COMPLETE").unwrap().0;
    assert!(started < first_record, "{statuses:?}");
    assert!(complete > last_state, "{statuses:?}");
    for m in msgs
        .iter()
        .filter(|m| m["type"] == "TRACE" && m["trace"]["type"] == "STREAM_STATUS")
    {
        assert_eq!(
            m["trace"]["stream_status"]["stream_descriptor"]["name"],
            "Items"
        );
    }
}

#[test]
fn discover_and_spec_say_what_the_platform_needs() {
    let d = tempfile::TempDir::new().unwrap();
    workbook(d.path());
    let catalog = run(d.path(), &["discover"], None);
    let stream = &catalog.last().unwrap()["catalog"]["streams"][0];
    assert_eq!(stream["is_resumable"], true, "{stream}");
    let spec = run(d.path(), &["spec"], None);
    let url = spec[0]["spec"]["documentationUrl"].as_str().unwrap_or("");
    assert!(url.starts_with("https://"), "documentationUrl: {url:?}");
}
