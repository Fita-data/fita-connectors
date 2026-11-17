//! Names in the config schema: which look like secrets, and how to title them.

use regex::Regex;

/// The secret name rule of Airbyte's standard tests (`is_secret_property_name`).
pub fn is_secret_name(name: &str, siblings: &[&str]) -> bool {
    const EXACT: &[&str] = &[
        "access_token",
        "api_token",
        "certificate",
        "client_secret",
        "client_token",
        "credentials",
        "jwt",
        "key",
        "password",
        "refresh_token",
        "secret",
        "service_account",
        "service_account_info",
        "token",
    ];
    const SUFFIXES: &[&str] = &[
        "_token",
        "_secret",
        "password",
        "api_key",
        "apikey",
        "secret_key",
        "private_key",
        "access_key",
    ];
    let n = snake(name);
    if EXACT.contains(&n.as_str()) {
        return true;
    }
    if !SUFFIXES.iter().any(|s| n.ends_with(s)) {
        return false;
    }
    if n.ends_with("access_key") && !n.ends_with("secret_access_key") {
        return !siblings.iter().filter(|s| **s != name).any(|s| {
            let s = snake(s);
            s == "secret" || s.ends_with("_secret") || s.ends_with("secret_key")
        });
    }
    true
}

fn snake(name: &str) -> String {
    let re = Regex::new(r"([a-z0-9])([A-Z])").expect("valid regex");
    re.replace_all(name, "${1}_${2}")
        .to_lowercase()
        .replace('-', "_")
}

/// `header_row` becomes `Header row`.
pub fn humanize(name: &str) -> String {
    let words = snake(name).replace('_', " ");
    let mut c = words.trim().chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
