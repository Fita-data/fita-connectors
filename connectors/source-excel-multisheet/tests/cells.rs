//! How workbook cells map to JSON values.

use calamine::{CellErrorType, DataRef, ExcelDateTime, ExcelDateTimeType};
use serde_json::{json, Value};
use source_excel_multisheet::client::to_json;

#[test]
fn numbers() {
    assert_eq!(to_json(&DataRef::Float(3.0)), json!(3));
    assert_eq!(to_json(&DataRef::Float(-2.5)), json!(-2.5));
    assert_eq!(to_json(&DataRef::Float(1e300)), json!(1e300));
    assert_eq!(to_json(&DataRef::Float(f64::NAN)), json!("NaN"));
    assert_eq!(to_json(&DataRef::Int(7)), json!(7));
}

#[test]
fn text_bool_errors_and_empty() {
    assert_eq!(to_json(&DataRef::SharedString("a")), json!("a"));
    assert_eq!(to_json(&DataRef::String("inline".into())), json!("inline"));
    assert_eq!(to_json(&DataRef::Bool(false)), json!(false));
    assert_eq!(
        to_json(&DataRef::Error(CellErrorType::Div0)),
        json!("#DIV/0!")
    );
    assert_eq!(to_json(&DataRef::Empty), Value::Null);
}

#[test]
fn dates_times_and_durations() {
    let cell = |value, kind| to_json(&DataRef::DateTime(ExcelDateTime::new(value, kind, false)));
    assert_eq!(
        cell(45301.0, ExcelDateTimeType::DateTime),
        json!("2024-01-10")
    );
    assert_eq!(
        cell(45301.5, ExcelDateTimeType::DateTime),
        json!("2024-01-10T12:00:00")
    );
    assert_eq!(cell(1.5, ExcelDateTimeType::TimeDelta), json!("PT129600S"));
    assert_eq!(
        cell(1e12, ExcelDateTimeType::DateTime),
        json!(1_000_000_000_000_i64),
        "outside the calendar"
    );
    assert_eq!(
        to_json(&DataRef::DateTimeIso("2024-01-10T09:30:00".into())),
        json!("2024-01-10T09:30:00")
    );
    assert_eq!(to_json(&DataRef::DurationIso("PT1H".into())), json!("PT1H"));
}
