use connector_doctor::rules::spec::local_paths::local_path_property;
use connector_doctor::rules::spec::names::{humanize, is_secret_name};
use connector_doctor::rules::spec::options::has_discriminator;
use connector_doctor::rules::spec::properties::{PropertyView, PROPERTY_RULES};
use serde_json::{json, Value};

#[test]
fn secret_names_follow_airbyte() {
    assert!(is_secret_name("api_key", &[]));
    assert!(is_secret_name("clientSecret", &[]));
    assert!(is_secret_name("password", &[]));
    assert!(!is_secret_name("path", &[]));
    assert!(is_secret_name("access_key", &[]));
    assert!(
        !is_secret_name("access_key", &["secret_key"]),
        "the public half of a key pair"
    );
    assert!(is_secret_name("aws_secret_access_key", &["access_key"]));
}

#[test]
fn titles_from_names() {
    assert_eq!(humanize("header_row"), "Header row");
    assert_eq!(humanize("apiKey"), "Api key");
    assert_eq!(humanize(""), "");
}

#[test]
fn only_location_options_count_as_a_remote_source() {
    let path = json!({"type": "string"});
    let auth = json!({"oneOf": [{"properties": {"token": {}}}]});
    let source = json!({"oneOf": [{"properties": {"url": {}}}]});
    assert_eq!(
        local_path_property(&json!({"properties": {"path": path, "auth": auth}})),
        Some("path")
    );
    assert_eq!(
        local_path_property(&json!({"properties": {"path": path, "source": source}})),
        None
    );
    assert_eq!(
        local_path_property(&json!({"properties": {"path": path, "bucket": {}}})),
        None
    );
    assert_eq!(
        local_path_property(&json!({"properties": {"path": {"type": "integer"}}})),
        None
    );
}

#[test]
fn options_need_a_common_constant() {
    let by_const = |v: &str| json!({"properties": {"kind": {"const": v}}});
    let by_enum = |v: &str| json!({"properties": {"kind": {"enum": [v]}}});
    assert!(has_discriminator(&[by_const("a"), by_enum("b")]));
    assert!(!has_discriminator(&[
        by_const("a"),
        json!({"properties": {"other": {"const": "b"}}})
    ]));
    assert!(!has_discriminator(&[]));
}

fn rules_on(name: &str, schema: Value) -> Vec<String> {
    let view = PropertyView {
        name,
        schema: &schema,
        pointer: "/properties/x",
        siblings: &[],
        location: None,
    };
    PROPERTY_RULES
        .iter()
        .filter_map(|r| r.check(&view))
        .map(|f| f.rule.to_string())
        .collect()
}

#[test]
fn property_rules() {
    assert!(rules_on(
        "token",
        json!({"type": "string", "title": "T", "description": "D"})
    )
    .contains(&"S004".to_string()));
    assert_eq!(
        rules_on(
            "token",
            json!({"type": "string", "title": "T", "description": "D", "airbyte_secret": false})
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        rules_on(
            "settings",
            json!({"type": "object", "title": "T", "description": "D", "airbyte_secret": true})
        ),
        ["S005"]
    );
    assert_eq!(rules_on("a", json!({"type": "string"})), ["S006", "S007"]);
    assert_eq!(
        rules_on(
            "a",
            json!({"type": "integer", "title": "T", "description": "D", "default": "six"})
        ),
        ["S009"]
    );
    assert_eq!(
        rules_on(
            "a",
            json!({"type": "strange", "title": "T", "description": "D", "default": 1})
        ),
        Vec::<String>::new(),
        "an invalid schema is S002's business"
    );
}
