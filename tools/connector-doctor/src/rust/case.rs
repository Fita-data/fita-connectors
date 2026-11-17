//! serde's case conventions as strategies: one type per `rename_all` value, created by
//! [`case_convention`].
//!
//! Identifiers come in Rust style: variants in PascalCase, fields in snake_case. Each convention
//! turns both into the name serde writes, the same way serde does.

use std::fmt;

pub trait CaseConvention: Sync {
    /// The value of `rename_all` that selects it, like `camelCase`.
    fn name(&self) -> &'static str;
    /// The serialized name of a PascalCase variant.
    fn variant(&self, ident: &str) -> String;
    /// The serialized name of a snake_case field.
    fn field(&self, ident: &str) -> String;
}

impl fmt::Debug for dyn CaseConvention {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The convention for a `rename_all` value, or `None` when serde does not know it either.
pub fn case_convention(name: &str) -> Option<&'static dyn CaseConvention> {
    CONVENTIONS.iter().copied().find(|c| c.name() == name)
}

pub static CONVENTIONS: [&dyn CaseConvention; 8] = [
    &Lowercase,
    &Uppercase,
    &PascalCase,
    &CamelCase,
    &SnakeCase,
    &ScreamingSnakeCase,
    &KebabCase,
    &ScreamingKebabCase,
];

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_ascii_lowercase().to_string() + c.as_str())
        .unwrap_or_default()
}

/// `AppendDedup` becomes `append_dedup`.
fn snake_from_pascal(ident: &str) -> String {
    let mut out = String::new();
    for (i, ch) in ident.char_indices() {
        if i > 0 && ch.is_uppercase() {
            out.push('_');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

/// `source_stats` becomes `SourceStats`.
fn pascal_from_snake(ident: &str) -> String {
    ident
        .split('_')
        .map(|word| {
            let mut c = word.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

pub struct Lowercase;
impl CaseConvention for Lowercase {
    fn name(&self) -> &'static str {
        "lowercase"
    }
    fn variant(&self, ident: &str) -> String {
        ident.to_ascii_lowercase()
    }
    fn field(&self, ident: &str) -> String {
        ident.to_string()
    }
}

pub struct Uppercase;
impl CaseConvention for Uppercase {
    fn name(&self) -> &'static str {
        "UPPERCASE"
    }
    fn variant(&self, ident: &str) -> String {
        ident.to_ascii_uppercase()
    }
    fn field(&self, ident: &str) -> String {
        ident.to_ascii_uppercase()
    }
}

pub struct PascalCase;
impl CaseConvention for PascalCase {
    fn name(&self) -> &'static str {
        "PascalCase"
    }
    fn variant(&self, ident: &str) -> String {
        ident.to_string()
    }
    fn field(&self, ident: &str) -> String {
        pascal_from_snake(ident)
    }
}

pub struct CamelCase;
impl CaseConvention for CamelCase {
    fn name(&self) -> &'static str {
        "camelCase"
    }
    fn variant(&self, ident: &str) -> String {
        lower_first(ident)
    }
    fn field(&self, ident: &str) -> String {
        lower_first(&pascal_from_snake(ident))
    }
}

pub struct SnakeCase;
impl CaseConvention for SnakeCase {
    fn name(&self) -> &'static str {
        "snake_case"
    }
    fn variant(&self, ident: &str) -> String {
        snake_from_pascal(ident)
    }
    fn field(&self, ident: &str) -> String {
        ident.to_string()
    }
}

pub struct ScreamingSnakeCase;
impl CaseConvention for ScreamingSnakeCase {
    fn name(&self) -> &'static str {
        "SCREAMING_SNAKE_CASE"
    }
    fn variant(&self, ident: &str) -> String {
        snake_from_pascal(ident).to_ascii_uppercase()
    }
    fn field(&self, ident: &str) -> String {
        ident.to_ascii_uppercase()
    }
}

pub struct KebabCase;
impl CaseConvention for KebabCase {
    fn name(&self) -> &'static str {
        "kebab-case"
    }
    fn variant(&self, ident: &str) -> String {
        snake_from_pascal(ident).replace('_', "-")
    }
    fn field(&self, ident: &str) -> String {
        ident.replace('_', "-")
    }
}

pub struct ScreamingKebabCase;
impl CaseConvention for ScreamingKebabCase {
    fn name(&self) -> &'static str {
        "SCREAMING-KEBAB-CASE"
    }
    fn variant(&self, ident: &str) -> String {
        snake_from_pascal(ident)
            .to_ascii_uppercase()
            .replace('_', "-")
    }
    fn field(&self, ident: &str) -> String {
        ident.to_ascii_uppercase().replace('_', "-")
    }
}

/// A PascalCase identifier for an enum value like `soft_delete` or `STREAM_STATUS`.
pub fn pascal_ident(value: &str) -> String {
    let keep_case = value.chars().any(|c| c.is_ascii_lowercase());
    let mut out = String::new();
    let mut upper = true;
    for ch in value.chars() {
        if !ch.is_ascii_alphanumeric() {
            upper = true;
        } else if upper {
            out.push(ch.to_ascii_uppercase());
            upper = false;
        } else if keep_case {
            out.push(ch);
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'V');
    }
    out
}
