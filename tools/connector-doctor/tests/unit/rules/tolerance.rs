use connector_doctor::rules::tolerance::diagnosis::{enum_fix, unknown_variant};

#[test]
fn reads_serde_unknown_variant_errors() {
    let text = "Invalid catalog: unknown variant `update`, expected one of `append`, `overwrite`, `append_dedup` at line 1";
    let (value, known) = unknown_variant(text).unwrap();
    assert_eq!(value, "update");
    assert_eq!(known, ["append", "overwrite", "append_dedup"]);
    assert_eq!(unknown_variant("something else"), None);
    assert_eq!(
        unknown_variant("unknown variant `x`, expected nothing useful"),
        None
    );
}

#[test]
fn finds_the_official_enum_and_the_missing_values() {
    let (official, missing) = enum_fix(
        "update",
        &["append".into(), "overwrite".into(), "append_dedup".into()],
    )
    .unwrap();
    assert_eq!(official, "DestinationSyncMode");
    assert_eq!(missing, ["update", "soft_delete"]);
    assert_eq!(enum_fix("nothing", &["something".into()]), None);
}
