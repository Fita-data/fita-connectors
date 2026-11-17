//! P007: metadata.yaml exists and matches the crate. Also the source of the Docker repository
//! name for the Dockerfile.

use serde_json::Value;

use crate::finding::Finding;
use crate::fix::plan::FixPlan;
use crate::project::Project;
use crate::templates::{self, DOCS_URL_PLACEHOLDER, REPOSITORY_PLACEHOLDER};

fn metadata_value(p: &Project) -> Option<Value> {
    let text = std::fs::read_to_string(p.dir.join("metadata.yaml")).ok()?;
    serde_norway::from_str(&text).ok()
}

/// The Docker repository from metadata.yaml, or the placeholder a person fills in.
pub fn docker_repository(p: &Project) -> String {
    metadata_value(p)
        .and_then(|m| m["data"]["dockerRepository"].as_str().map(String::from))
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| REPOSITORY_PLACEHOLDER.to_string())
}

/// Airbyte's `connectorSubtype`, guessed from the connector name.
pub fn connector_subtype(name: &str) -> &'static str {
    const FILE: &[&str] = &[
        "excel",
        "xlsx",
        "csv",
        "file",
        "fixed-width",
        "sftp",
        "parquet",
    ];
    const DATABASE: &[&str] = &["postgres", "mysql", "mssql", "oracle", "sql", "db"];
    let name = name.to_lowercase();
    if FILE.iter().any(|w| name.contains(w)) {
        "file"
    } else if DATABASE.iter().any(|w| name.contains(w)) {
        "database"
    } else {
        "api"
    }
}

pub fn check(p: &Project) -> Vec<Finding> {
    let path = p.dir.join("metadata.yaml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return vec![Finding::error("P007", "The connector has no metadata.yaml")
            .key("missing")
            .auto(FixPlan::WriteFile {
                path,
                contents: templates::metadata(
                    p,
                    REPOSITORY_PLACEHOLDER,
                    &uuid::Uuid::new_v4().to_string(),
                    connector_subtype(&p.name),
                    DOCS_URL_PLACEHOLDER,
                ),
                reason: "metadata from the template, with a new definition id".into(),
            })];
    };
    let Ok(doc) = serde_norway::from_str::<Value>(&text) else {
        return vec![Finding::error("P007", "metadata.yaml is not valid YAML")
            .key("yaml")
            .manual("Fix the YAML syntax.")];
    };
    let data = &doc["data"];
    let mut out = Vec::new();
    let missing: Vec<&str> = [
        "name",
        "connectorType",
        "definitionId",
        "dockerRepository",
        "dockerImageTag",
        "documentationUrl",
        "license",
    ]
    .into_iter()
    .filter(|k| data.get(*k).is_none_or(Value::is_null))
    .collect();
    if !missing.is_empty() {
        out.push(
            Finding::error("P007", format!("metadata.yaml has no {}", missing.join(", ")))
                .key(format!("fields:{}", missing.join(",")))
                .manual("Add the missing fields under data:, see tools/connector-doctor/templates/metadata.yaml."),
        );
    }
    if let Some(id) = data["definitionId"].as_str() {
        if uuid::Uuid::parse_str(id).is_err() {
            out.push(
                Finding::error("P007", "definitionId in metadata.yaml is not a UUID")
                    .key("definition-id")
                    .manual("Set definitionId to a UUID once and never change it; Airbyte identifies the connector by it."),
            );
        }
    }
    let tags: Vec<&str> = data["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !tags.iter().any(|t| t.starts_with("language:")) {
        out.push(
            Finding::warning("P007", "metadata.yaml has no language tag")
                .key("language")
                .manual("Add `- language:rust` under data.tags."),
        );
    }
    if let Some(tag) = data["dockerImageTag"].as_str() {
        if tag != p.version {
            out.push(
                Finding::error(
                    "P007",
                    format!(
                        "metadata.yaml says version {tag}, the crate is {}",
                        p.version
                    ),
                )
                .key("version")
                .auto(FixPlan::Replace {
                    path,
                    old: format!("dockerImageTag: {tag}"),
                    new: format!("dockerImageTag: {}", p.version),
                    reason: "use the crate version, which is the source of truth".into(),
                }),
            );
        }
    }
    out
}
