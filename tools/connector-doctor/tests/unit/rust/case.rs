use connector_doctor::rust::case::{case_convention, pascal_ident, CONVENTIONS};

#[test]
fn the_factory_knows_every_serde_convention() {
    let names = [
        "lowercase",
        "UPPERCASE",
        "PascalCase",
        "camelCase",
        "snake_case",
        "SCREAMING_SNAKE_CASE",
        "kebab-case",
        "SCREAMING-KEBAB-CASE",
    ];
    for name in names {
        assert_eq!(case_convention(name).map(|c| c.name()), Some(name));
    }
    assert!(case_convention("Title Case").is_none());
    assert_eq!(CONVENTIONS.len(), names.len());
}

#[test]
fn variants_and_fields_are_renamed_like_serde() {
    let variants: Vec<String> = CONVENTIONS
        .iter()
        .map(|c| c.variant("AppendDedup"))
        .collect();
    assert_eq!(
        variants,
        [
            "appenddedup",
            "APPENDDEDUP",
            "AppendDedup",
            "appendDedup",
            "append_dedup",
            "APPEND_DEDUP",
            "append-dedup",
            "APPEND-DEDUP"
        ]
    );
    let fields: Vec<String> = CONVENTIONS
        .iter()
        .map(|c| c.field("source_stats"))
        .collect();
    assert_eq!(
        fields,
        [
            "source_stats",
            "SOURCE_STATS",
            "SourceStats",
            "sourceStats",
            "source_stats",
            "SOURCE_STATS",
            "source-stats",
            "SOURCE-STATS"
        ]
    );
    let camel = case_convention("camelCase").unwrap();
    assert_eq!(camel.variant(""), "");
    assert_eq!(camel.field(""), "");
    assert_eq!(camel.field("connection_status"), "connectionStatus");
}

#[test]
fn identifiers_for_enum_values() {
    assert_eq!(pascal_ident("soft_delete"), "SoftDelete");
    assert_eq!(pascal_ident("STREAM_STATUS"), "StreamStatus");
    assert_eq!(pascal_ident("2fa"), "V2fa");
}
