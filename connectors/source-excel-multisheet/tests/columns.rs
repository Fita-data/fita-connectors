//! Column names from the header row.

use serde_json::json;
use source_excel_multisheet::streams::{column_letter, columns};

#[test]
fn letters() {
    assert_eq!(column_letter(0), "A");
    assert_eq!(column_letter(25), "Z");
    assert_eq!(column_letter(26), "AA");
    assert_eq!(column_letter(701), "ZZ");
    assert_eq!(column_letter(702), "AAA");
}

#[test]
fn header_names() {
    let cells = vec![
        (0, json!("Id")),
        (1, json!(" Name ")),
        (3, json!("Name")),
        (4, json!(2024)),
        (5, json!("_row")),
    ];
    let names: Vec<String> = columns(&cells).into_iter().map(|c| c.name).collect();
    assert_eq!(
        names,
        ["Id", "Name", "column_C", "Name_2", "2024", "_row_2"]
    );
}

#[test]
fn empty_header() {
    assert!(columns(&[]).is_empty());
}
