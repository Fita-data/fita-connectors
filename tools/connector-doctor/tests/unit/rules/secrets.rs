use connector_doctor::rules::read::secrets::secret_values;
use serde_json::json;

#[test]
fn secrets_come_from_strings_and_numbers_of_marked_fields() {
    let spec = json!({"properties": {
        "a": {"airbyte_secret": true},
        "b": {"airbyte_secret": true},
        "c": {"airbyte_secret": true},
        "short": {"airbyte_secret": true},
        "plain": {},
        "nested": {"properties": {"d": {"airbyte_secret": true}}},
        "auth": {"oneOf": [{"properties": {"token": {"airbyte_secret": true}}}]}
    }});
    let config = json!({
        "a": "secret-text", "b": 123456789, "c": true, "short": "abc", "plain": "not-a-secret",
        "nested": {"d": "nested-secret"}, "auth": {"token": "token-value-123"}
    });
    let pointers: Vec<String> = secret_values(&spec, &config)
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(pointers, ["/a", "/auth/token", "/b", "/nested/d"]);
}
