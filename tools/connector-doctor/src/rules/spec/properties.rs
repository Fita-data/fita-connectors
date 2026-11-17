//! Rules for each config field. Each rule is a [`PropertyRule`] strategy; [`PROPERTY_RULES`]
//! lists them, and the spec check runs every one on every field.

use serde_json::Value;

use super::names::{humanize, is_secret_name};
use crate::finding::{Finding, Location};
use crate::fix::plan::{Choice, Decision, DecisionKind, FixPlan, TextTarget};
use crate::rules::schema::declared_types;

/// A config field as a rule sees it.
pub struct PropertyView<'a> {
    pub name: &'a str,
    pub schema: &'a Value,
    /// JSON pointer of the field in the config schema.
    pub pointer: &'a str,
    /// Names of the other fields of the same object.
    pub siblings: &'a [&'a str],
    pub location: Option<Location>,
}

impl PropertyView<'_> {
    /// Strings and numbers can hold a secret; so can a field without a declared type.
    fn can_hold_secret(&self) -> bool {
        let types = declared_types(self.schema);
        types.is_empty()
            || types
                .iter()
                .any(|t| ["string", "integer", "number"].contains(&t.as_str()))
    }

    fn spec_set(&self, key: &str, value: Value) -> FixPlan {
        FixPlan::SpecSet {
            pointer: self.pointer.into(),
            key: key.into(),
            value,
        }
    }
}

pub trait PropertyRule: Sync {
    fn check(&self, p: &PropertyView) -> Option<Finding>;
}

pub static PROPERTY_RULES: [&dyn PropertyRule; 5] = [
    &UnmarkedSecret,
    &SecretOnWrongType,
    &MissingTitle,
    &MissingDescription,
    &InvalidDefault,
];

/// S004: a secret-looking field without `airbyte_secret`. A person decides; "not a secret" is
/// recorded as `airbyte_secret: false` so the question is not asked again.
pub struct UnmarkedSecret;

impl PropertyRule for UnmarkedSecret {
    fn check(&self, p: &PropertyView) -> Option<Finding> {
        let unmarked = is_secret_name(p.name, p.siblings)
            && p.can_hold_secret()
            && p.schema.get("airbyte_secret").is_none();
        unmarked.then(|| {
            Finding::error(
                "S004",
                format!(
                    "`{}` looks like a secret but is not marked airbyte_secret",
                    p.name
                ),
            )
            .key(p.pointer.to_string())
            .location(p.location.clone())
            .decide(Decision {
                question: format!(
                    "Does `{}` hold a secret, like a password, token or key?",
                    p.name
                ),
                kind: DecisionKind::Choose(vec![
                    Choice {
                        label: "Yes, mark it as airbyte_secret: true".into(),
                        plan: Some(p.spec_set("airbyte_secret", Value::Bool(true))),
                    },
                    Choice {
                        label: "No, record airbyte_secret: false so this is not asked again".into(),
                        plan: Some(p.spec_set("airbyte_secret", Value::Bool(false))),
                    },
                ]),
            })
        })
    }
}

/// S005: `airbyte_secret` on a value that cannot be masked.
pub struct SecretOnWrongType;

impl PropertyRule for SecretOnWrongType {
    fn check(&self, p: &PropertyView) -> Option<Finding> {
        (p.schema["airbyte_secret"] == true && !p.can_hold_secret()).then(|| {
            let types = declared_types(p.schema).join(" or ");
            Finding::error(
                "S005",
                format!(
                    "`{}` is marked airbyte_secret but its type is {types}",
                    p.name
                ),
            )
            .key(p.pointer.to_string())
            .location(p.location.clone())
            .manual("Move airbyte_secret to the string field inside it that holds the secret.")
        })
    }
}

/// S006: a field without a title gets one from its name.
pub struct MissingTitle;

impl PropertyRule for MissingTitle {
    fn check(&self, p: &PropertyView) -> Option<Finding> {
        p.schema.get("title").is_none().then(|| {
            Finding::warning("S006", format!("`{}` has no title", p.name))
                .key(p.pointer.to_string())
                .location(p.location.clone())
                .auto(p.spec_set("title", Value::String(humanize(p.name))))
        })
    }
}

/// S007: a field without a description; a person writes it.
pub struct MissingDescription;

impl PropertyRule for MissingDescription {
    fn check(&self, p: &PropertyView) -> Option<Finding> {
        p.schema.get("description").is_none().then(|| {
            Finding::warning("S007", format!("`{}` has no description", p.name))
                .key(p.pointer.to_string())
                .location(p.location.clone())
                .decide(Decision {
                    question: format!(
                        "Describe `{}` for the config form, in one sentence.",
                        p.name
                    ),
                    kind: DecisionKind::Text {
                        hint: "Say what the value is and give an example.".into(),
                        target: TextTarget::Spec {
                            pointer: p.pointer.into(),
                            key: "description".into(),
                        },
                    },
                })
        })
    }
}

/// S009: a default that does not validate against its own field.
pub struct InvalidDefault;

impl PropertyRule for InvalidDefault {
    fn check(&self, p: &PropertyView) -> Option<Finding> {
        let default = p.schema.get("default")?;
        let mut schema = p.schema.clone();
        schema.as_object_mut()?.remove("default");
        let error = jsonschema::draft7::new(&schema)
            .ok()?
            .validate(default)
            .err()?;
        Some(
            Finding::error(
                "S009",
                format!("The default of `{}` is not valid for the field", p.name),
            )
            .key(p.pointer.to_string())
            .evidence(error.to_string())
            .location(p.location.clone())
            .manual("Change the default so it matches the field type and limits."),
        )
    }
}
