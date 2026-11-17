//! The official Airbyte protocol, from `schema/airbyte_protocol.json`.
//!
//! The official schema is lenient: it allows unknown keys and makes almost every field optional,
//! so a message with `connection_status` instead of `connectionStatus` passes it. The doctor
//! therefore uses it two ways:
//!
//! - lenient, with a JSON Schema validator, for types and enum values;
//! - strict, with [`Protocol::unknown_keys`] and [`Protocol::payload_key`], for what our
//!   connectors emit: every key must be an official one, and each message carries its payload
//!   under the official key.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use jsonschema::Validator;
use serde_json::{json, Value};

const SCHEMA: &str = include_str!("../schema/airbyte_protocol.json");

pub struct Protocol {
    root: Value,
    validators: std::sync::Mutex<BTreeMap<String, &'static Validator>>,
}

/// A key in an emitted message that the official protocol does not define at that place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKey {
    /// JSON pointer of the object holding the key.
    pub parent: String,
    pub key: String,
    /// The official key with the same name in another case style, like `connectionStatus`.
    pub official: Option<String>,
    /// Definition name of the object holding the key, like `AirbyteMessage`.
    pub definition: Option<String>,
}

impl Protocol {
    /// A protocol from another schema with `definitions`, like a newer protocol version. The
    /// doctor itself uses the bundled one, from [`protocol`].
    pub fn from_schema(root: Value) -> Self {
        Self {
            root,
            validators: Default::default(),
        }
    }
}

pub fn protocol() -> &'static Protocol {
    static PROTOCOL: OnceLock<Protocol> = OnceLock::new();
    PROTOCOL.get_or_init(|| Protocol {
        root: serde_json::from_str(SCHEMA).expect("bundled protocol schema is valid JSON"),
        validators: Default::default(),
    })
}

/// Lowercase with `_` and `-` removed, so `connection_status`, `connectionStatus` and
/// `CONNECTION_STATUS` compare equal.
pub fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '_' && *c != '-')
        .flat_map(char::to_lowercase)
        .collect()
}

impl Protocol {
    pub fn version(&self) -> &str {
        self.root["x-protocol-models-version"]
            .as_str()
            .unwrap_or("unknown")
    }

    pub fn definition(&self, name: &str) -> Option<&Value> {
        self.root["definitions"].get(name)
    }

    pub fn definitions(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.root["definitions"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.iter())
    }

    /// Every enum in the protocol, by definition name.
    pub fn enums(&self) -> Vec<(String, Vec<String>)> {
        self.definitions()
            .filter_map(|(name, def)| {
                let values = def.get("enum")?.as_array()?;
                Some((
                    name.clone(),
                    values
                        .iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect(),
                ))
            })
            .collect()
    }

    pub fn enum_values(&self, name: &str) -> Vec<String> {
        self.enums()
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
            .unwrap_or_default()
    }

    /// A validator for one definition, built once and kept for the life of the process.
    pub fn validator(&self, definition: &str) -> &'static Validator {
        let mut cache = self.validators.lock().expect("validator cache lock");
        if let Some(v) = cache.get(definition) {
            return v;
        }
        let schema = json!({
            "$ref": format!("#/definitions/{definition}"),
            "definitions": self.root["definitions"].clone(),
        });
        let validator: &'static Validator = Box::leak(Box::new(
            jsonschema::draft7::new(&schema).expect("bundled protocol schema compiles"),
        ));
        cache.insert(definition.to_string(), validator);
        validator
    }

    /// Lenient validation against a definition. Returns `pointer: message` lines.
    pub fn validate(&self, definition: &str, instance: &Value) -> Vec<String> {
        self.validator(definition)
            .iter_errors(instance)
            .map(|e| {
                let path = e.instance_path().to_string();
                if path.is_empty() {
                    e.to_string()
                } else {
                    format!("{path}: {e}")
                }
            })
            .collect()
    }

    /// Follows `$ref` and merges `allOf`, the two ways the schema points at definitions.
    fn resolve<'a>(&'a self, node: &'a Value) -> (&'a Value, Option<String>) {
        let mut node = node;
        let mut name = None;
        for _ in 0..16 {
            if let Some(r) = node.get("$ref").and_then(Value::as_str) {
                let def = r.trim_start_matches("#/definitions/");
                name = Some(def.to_string());
                match self.definition(def) {
                    Some(d) => node = d,
                    None => break,
                }
            } else if let Some([single]) = node
                .get("allOf")
                .and_then(Value::as_array)
                .map(|a| a.as_slice())
            {
                node = single;
            } else {
                break;
            }
        }
        (node, name)
    }

    /// The key that holds the payload of a message whose type is `type_value`, for a definition
    /// with a `type` discriminator: `CONNECTION_STATUS` in `AirbyteMessage` is `connectionStatus`,
    /// `STREAM_STATUS` in `AirbyteTraceMessage` is `stream_status`.
    pub fn payload_key(&self, definition: &str, type_value: &str) -> Option<String> {
        if definition == "AirbyteStateMessage" && type_value == "LEGACY" {
            return Some("data".into());
        }
        let def = self.definition(definition)?;
        let wanted = normalize(type_value);
        def.get("properties")?
            .as_object()?
            .keys()
            .find(|k| k.as_str() != "type" && normalize(k) == wanted)
            .cloned()
    }

    /// Keys in `instance` that the official definition does not have, recursively.
    pub fn unknown_keys(&self, definition: &str, instance: &Value) -> Vec<UnknownKey> {
        let mut out = Vec::new();
        let node = json!({ "$ref": format!("#/definitions/{definition}") });
        self.walk(&node, instance, String::new(), &mut out);
        out
    }

    fn walk(&self, node: &Value, instance: &Value, pointer: String, out: &mut Vec<UnknownKey>) {
        let (node, name) = self.resolve(node);
        match instance {
            Value::Object(map) => {
                if let Some(props) = node
                    .get("properties")
                    .and_then(Value::as_object)
                    .filter(|p| !p.is_empty())
                {
                    for (key, value) in map {
                        let child = format!("{pointer}/{}", escape(key));
                        match props.get(key) {
                            Some(schema) => self.walk(schema, value, child, out),
                            None => out.push(UnknownKey {
                                parent: if pointer.is_empty() {
                                    "/".into()
                                } else {
                                    pointer.clone()
                                },
                                key: key.clone(),
                                official: props
                                    .keys()
                                    .find(|k| normalize(k) == normalize(key))
                                    .cloned(),
                                definition: name.clone(),
                            }),
                        }
                    }
                } else if let Some(extra) =
                    node.get("additionalProperties").filter(|v| v.is_object())
                {
                    for (key, value) in map {
                        self.walk(extra, value, format!("{pointer}/{}", escape(key)), out);
                    }
                }
                // An object without properties (or with an empty properties map, like AirbyteStateBlob)
                // is a free-form blob: record data, state, schemas.
            }
            Value::Array(items) => {
                if let Some(item_schema) = node.get("items").filter(|v| v.is_object()) {
                    for (i, item) in items.iter().enumerate() {
                        self.walk(item_schema, item, format!("{pointer}/{i}"), out);
                    }
                }
            }
            _ => {}
        }
    }

    /// Property names of a definition, and which of them are required.
    pub fn fields(&self, definition: &str) -> (Vec<String>, Vec<String>) {
        let Some(def) = self.definition(definition) else {
            return (Vec::new(), Vec::new());
        };
        let props = def
            .get("properties")
            .and_then(Value::as_object)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        let required = def
            .get("required")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        (props, required)
    }
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}
