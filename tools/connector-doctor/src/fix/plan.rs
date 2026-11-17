//! Machine-readable fixes and the questions asked before a decision fix.

use std::path::PathBuf;

use serde_json::Value;

/// One fix the doctor knows how to apply. Each variant is turned into file edits by
/// [`crate::fix::edits_for`], applied, and then verified by checking the connector again.
#[derive(Debug, Clone, PartialEq)]
pub enum FixPlan {
    /// A Rust field serializes to `wrong` where the Airbyte protocol expects `right`. Adds
    /// `#[serde(rename = "right")]` to the field and updates test code that asserts `wrong`.
    RenameSerdeKey {
        wrong: String,
        right: String,
        /// Where the key was seen, for messages only.
        seen_at: String,
    },
    /// A Rust enum rejects values that the Airbyte protocol allows. Adds the missing variants.
    AddEnumVariants {
        /// The values the Rust enum accepts today, as reported by serde.
        known: Vec<String>,
        /// Official values the enum is missing.
        missing: Vec<String>,
        /// Name of the official enum, for messages only.
        official: String,
    },
    /// Sets `key` to `value` on the object at `pointer` in the connector spec, wherever the
    /// spec is written (a `json!` block in Rust or a JSON file).
    SpecSet {
        pointer: String,
        key: String,
        value: Value,
    },
    /// Creates or replaces a whole file.
    WriteFile {
        path: PathBuf,
        contents: String,
        reason: String,
    },
    /// Replaces one exact piece of text in a file.
    Replace {
        path: PathBuf,
        old: String,
        new: String,
        reason: String,
    },
    /// Adds a path to `members` in the workspace Cargo.toml.
    AddWorkspaceMember {
        member: String,
    },
    Several(Vec<FixPlan>),
}

impl FixPlan {
    /// The single steps of the plan, in order. A [`FixPlan::Several`] is flattened.
    pub fn steps(&self) -> Vec<&FixPlan> {
        match self {
            FixPlan::Several(plans) => plans.iter().flat_map(FixPlan::steps).collect(),
            step => vec![step],
        }
    }

    pub fn describe(&self) -> String {
        match self {
            FixPlan::RenameSerdeKey {
                wrong,
                right,
                seen_at,
            } => format!(
                "Rename the serialized field `{wrong}` to `{right}` ({seen_at}) with a serde rename, and update tests that assert `{wrong}`"
            ),
            FixPlan::AddEnumVariants {
                missing, official, ..
            } => format!(
                "Add the values {} to the Rust enum that models `{official}`",
                missing
                    .iter()
                    .map(|m| format!("`{m}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            FixPlan::SpecSet {
                pointer,
                key,
                value,
            } => format!("Set `{key}: {value}` on `{pointer}` in the spec"),
            FixPlan::WriteFile { path, reason, .. } => {
                format!("Write {} ({reason})", path.display())
            }
            FixPlan::Replace { path, reason, .. } => format!("Edit {} ({reason})", path.display()),
            FixPlan::AddWorkspaceMember { member } => {
                format!("Add `{member}` to the workspace members in Cargo.toml")
            }
            FixPlan::Several(plans) => plans
                .iter()
                .map(FixPlan::describe)
                .collect::<Vec<_>>()
                .join("; "),
        }
    }
}

/// A fix that needs a person to choose or write something first.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub question: String,
    pub kind: DecisionKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DecisionKind {
    /// Pick one option. An option without a plan means "leave it as it is".
    Choose(Vec<Choice>),
    /// Write a piece of text, which is then put in place by the target.
    Text { hint: String, target: TextTarget },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub label: String,
    pub plan: Option<FixPlan>,
}

/// Where a text answer goes.
#[derive(Debug, Clone, PartialEq)]
pub enum TextTarget {
    /// Replace `placeholder` with the answer in every file of `paths` that contains it.
    Placeholder {
        paths: Vec<PathBuf>,
        placeholder: String,
    },
    /// Set a string key on a spec object.
    Spec { pointer: String, key: String },
}

impl TextTarget {
    pub fn plan(&self, answer: &str) -> FixPlan {
        match self {
            TextTarget::Placeholder { paths, placeholder } => FixPlan::Several(
                paths
                    .iter()
                    .map(|path| FixPlan::Replace {
                        path: path.clone(),
                        old: placeholder.clone(),
                        new: answer.to_string(),
                        reason: "text you provided".into(),
                    })
                    .collect(),
            ),
            TextTarget::Spec { pointer, key } => FixPlan::SpecSet {
                pointer: pointer.clone(),
                key: key.clone(),
                value: Value::String(answer.to_string()),
            },
        }
    }
}
