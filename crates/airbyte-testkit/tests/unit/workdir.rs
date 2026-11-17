//! The temporary directory and the configured catalog.

use airbyte_protocol::{ConfiguredAirbyteCatalog, DestinationSyncMode, SyncMode};
use airbyte_testkit::{configured_catalog, Workdir};
use serde_json::{json, Value};

fn read_json(path: &std::path::Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn files_live_in_the_directory_until_it_is_dropped() {
    let work = Workdir::new();
    let config = work.write_json("config.json", &json!({"path": "book.xlsx"}));
    assert_eq!(config, work.path("config.json"));
    assert_eq!(read_json(&config), json!({"path": "book.xlsx"}));
    assert!(!work.path("missing.json").exists());
    drop(work);
    assert!(!config.exists());
}

#[test]
fn default_is_a_new_directory() {
    let (a, b) = (Workdir::default(), Workdir::default());
    assert_ne!(a.path(""), b.path(""));
    assert!(a.path("").is_dir());
}

#[test]
#[should_panic(expected = "cannot write")]
fn writing_outside_an_existing_directory_panics() {
    Workdir::new().write_json("no/such/dir/config.json", &json!({}));
}

#[test]
fn the_catalog_selects_each_stream_for_a_full_refresh() {
    let work = Workdir::new();
    let path = work.catalog(&["Customers", "Products"]);
    assert_eq!(path, work.path("catalog.json"));
    assert_eq!(
        read_json(&path),
        configured_catalog(&["Customers", "Products"])
    );
    let catalog: ConfiguredAirbyteCatalog = serde_json::from_value(read_json(&path)).unwrap();
    let names: Vec<&str> = catalog
        .streams
        .iter()
        .map(|s| s.stream.name.as_str())
        .collect();
    assert_eq!(names, ["Customers", "Products"]);
    for stream in &catalog.streams {
        assert_eq!(stream.sync_mode, SyncMode::FullRefresh);
        assert_eq!(
            stream.destination_sync_mode,
            Some(DestinationSyncMode::Overwrite)
        );
        assert_eq!(stream.stream.supported_sync_modes, [SyncMode::FullRefresh]);
        assert_eq!(stream.stream.json_schema, json!({"type": "object"}));
    }
    assert_eq!(configured_catalog(&[]), json!({"streams": []}));
}
