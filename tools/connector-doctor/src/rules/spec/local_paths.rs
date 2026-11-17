//! S010: in Airbyte the connector runs in a container where only the config is mounted, so a
//! config that only takes a local path cannot reach the user's file.

use regex::Regex;
use serde_json::{Map, Value};

use crate::finding::Finding;
use crate::project::Project;
use crate::rules::schema::declared_types;
use crate::spec_source;

/// Words in a field name that point at a remote location.
const REMOTE_WORDS: &[&str] = &["url", "bucket", "provider", "storage", "endpoint", "host"];

fn names_remote(name: &str) -> bool {
    let name = name.to_lowercase();
    REMOTE_WORDS.iter().any(|w| name.contains(w))
}

/// A remote source is offered when a field, or a field of a `oneOf` option, names a location.
/// A `oneOf` for something else, like authentication, does not count.
fn offers_remote(props: &Map<String, Value>) -> bool {
    props.keys().any(|k| names_remote(k))
        || props.values().any(|p| {
            p["oneOf"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v["properties"].as_object())
                .any(|m| m.keys().any(|k| names_remote(k)))
        })
}

/// The top-level string field that takes a local path, when the spec offers no remote source.
pub fn local_path_property(spec: &Value) -> Option<&str> {
    let props = spec["properties"].as_object()?;
    let path_like = Regex::new(r"(?i)(^|_)(path|file|file_?path|filename|directory|dir|folder)$")
        .expect("valid regex");
    let (name, _) = props
        .iter()
        .find(|(k, p)| path_like.is_match(k) && declared_types(p).iter().any(|t| t == "string"))?;
    (!offers_remote(props)).then_some(name.as_str())
}

pub fn check(project: &Project, spec: &Value) -> Option<Finding> {
    let name = local_path_property(spec)?;
    Some(
        Finding::warning("S010", format!("`{name}` is a local path, which does not exist inside the Airbyte container"))
            .key(name.to_string())
            .location(spec_source::locate(project, spec, &format!("/properties/{name}")))
            .manual(
                "Let the user choose where the file comes from with a oneOf: a local path for a mounted volume, an HTTPS URL, \
                 or S3-compatible storage. Download remote files to a temporary file before reading them.",
            ),
    )
}
