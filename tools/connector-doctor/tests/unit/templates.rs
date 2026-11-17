use connector_doctor::templates::{
    config_table, refresh_config_table, title, TABLE_END, TABLE_START,
};
use serde_json::json;

use crate::support::workspace_with;

#[test]
fn config_table_from_the_spec() {
    let spec = json!({
        "required": ["path"],
        "properties": {
            "token": {"type": "string", "airbyte_secret": true, "description": "API token", "order": 1},
            "path": {"type": "string", "description": "Path | file", "order": 0},
            "a": {"type": ["null", "string"], "default": "x"},
            "b": {"oneOf": []},
            "c": {}
        }
    });
    let t = config_table(&spec);
    let lines: Vec<&str> = t.lines().collect();
    assert_eq!(lines[2], "| `path` | string | yes | Path \\| file |");
    assert_eq!(lines[3], "| `token` | string | no | Secret. API token |");
    assert!(
        t.contains("| `a` | null or string | no | Default `\"x\"`. |"),
        "{t}"
    );
    assert!(t.contains("| `b` | one of several options |"), "{t}");
    assert!(t.contains("| `c` |  | no |"), "{t}");
    assert_eq!(config_table(&json!({})).lines().count(), 2);
}

#[test]
fn refreshes_only_the_table() {
    let readme = format!("# X\n\n{TABLE_START}\nold\n{TABLE_END}\n\nrest\n");
    let out = refresh_config_table(&readme, &json!({"properties": {}})).unwrap();
    assert!(out.contains("| Field |") && !out.contains("old") && out.ends_with("rest\n"));
    assert_eq!(
        refresh_config_table(&format!("{TABLE_END}\n{TABLE_START}\n"), &json!({})),
        None
    );
    assert_eq!(refresh_config_table("no markers", &json!({})), None);
}

#[test]
fn titles_from_directory_names() {
    let (_d, mut p) = workspace_with(&[]);
    p.name = "source-excel-multisheet".into();
    assert_eq!(title(&p), "Excel Multisheet");
}
