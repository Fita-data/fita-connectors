//! Packaging files generated from `templates/`. Values the doctor cannot know are written as
//! `TODO(doctor)` placeholders, which the project rules then turn into questions.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::project::Project;

pub const DOCKERFILE: &str = include_str!("../templates/Dockerfile");
pub const METADATA: &str = include_str!("../templates/metadata.yaml");
pub const README: &str = include_str!("../templates/README.md");

/// First line of a Dockerfile the doctor may regenerate.
pub const MANAGED_MARKER: &str = "# Managed by connector-doctor";
pub const PLACEHOLDER_PREFIX: &str = "TODO(doctor)";
pub const REPOSITORY_PLACEHOLDER: &str = "TODO(doctor):docker_repository";
pub const DOCS_URL_PLACEHOLDER: &str = "TODO(doctor):documentation_url";
pub const TABLE_START: &str = "<!-- doctor:config-table:start -->";
pub const TABLE_END: &str = "<!-- doctor:config-table:end -->";

pub fn render(template: &str, vars: &BTreeMap<&str, String>) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    out
}

/// Human title from a directory name: `source-excel-multisheet` becomes `Excel Multisheet`.
pub fn title(project: &Project) -> String {
    project
        .name
        .trim_start_matches("source-")
        .trim_start_matches("destination-")
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn base_vars(project: &Project, docker_repository: &str) -> BTreeMap<&'static str, String> {
    BTreeMap::from([
        ("rel_dir", project.rel_dir.clone()),
        ("package", project.package.clone()),
        ("binary", project.binary.clone()),
        ("version", project.version.clone()),
        ("docker_repository", docker_repository.to_string()),
        ("title", title(project)),
    ])
}

pub fn dockerfile(project: &Project, docker_repository: &str) -> String {
    render(DOCKERFILE, &base_vars(project, docker_repository))
}

pub fn metadata(
    project: &Project,
    docker_repository: &str,
    definition_id: &str,
    subtype: &str,
    docs_url: &str,
) -> String {
    let mut vars = base_vars(project, docker_repository);
    vars.insert("definition_id", definition_id.to_string());
    vars.insert("subtype", subtype.to_string());
    vars.insert("documentation_url", docs_url.to_string());
    render(METADATA, &vars)
}

pub fn readme(project: &Project, spec: Option<&Value>) -> String {
    let mut vars = base_vars(project, "");
    vars.insert(
        "description",
        format!("{PLACEHOLDER_PREFIX}: say in one or two sentences what this connector reads and when to use it."),
    );
    vars.insert(
        "permissions",
        format!("{PLACEHOLDER_PREFIX}: list the access the connector needs, for example read access to the file or the API roles."),
    );
    vars.insert(
        "limits",
        format!("{PLACEHOLDER_PREFIX}: list what the connector does not support or does differently from the source."),
    );
    vars.insert("config_table", spec.map(config_table).unwrap_or_default());
    render(README, &vars)
}

/// Markdown table of the top-level config fields, from the spec.
pub fn config_table(spec: &Value) -> String {
    let required: Vec<&str> = spec["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut rows = vec![
        "| Field | Type | Required | Description |".to_string(),
        "| --- | --- | --- | --- |".to_string(),
    ];
    let Some(props) = spec["properties"].as_object() else {
        return rows.join("\n");
    };
    let mut entries: Vec<(&String, &Value)> = props.iter().collect();
    entries.sort_by_key(|(name, p)| (p["order"].as_i64().unwrap_or(i64::MAX), (*name).clone()));
    for (name, p) in entries {
        let kind = match &p["type"] {
            Value::String(s) => s.clone(),
            Value::Array(a) => a
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" or "),
            _ if p.get("oneOf").is_some() => "one of several options".into(),
            _ => String::new(),
        };
        let mut description = p["description"]
            .as_str()
            .unwrap_or_default()
            .replace('|', "\\|")
            .replace('\n', " ");
        if p["airbyte_secret"] == true {
            description = format!("Secret. {description}");
        }
        if let Some(d) = p.get("default") {
            description = format!("{description} Default `{d}`.").trim().to_string();
        }
        rows.push(format!(
            "| `{name}` | {kind} | {} | {description} |",
            if required.contains(&name.as_str()) {
                "yes"
            } else {
                "no"
            }
        ));
    }
    rows.join("\n")
}

/// The config table section of a README, regenerated from the spec.
pub fn refresh_config_table(readme: &str, spec: &Value) -> Option<String> {
    let start = readme.find(TABLE_START)? + TABLE_START.len();
    let end = readme.find(TABLE_END)?;
    if end < start {
        return None;
    }
    let mut out = readme.to_string();
    out.replace_range(start..end, &format!("\n{}\n", config_table(spec)));
    Some(out)
}
