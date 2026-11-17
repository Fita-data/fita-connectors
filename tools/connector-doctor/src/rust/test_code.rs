//! Which parts of a file are test code, and rewriting a JSON key in the string literals there.
//!
//! When a fix renames a serialized key, tests that assert the old key are wrong too, because
//! the official protocol decides which key is right.

use proc_macro2::TokenTree;
use syn::Item;

use super::serde_attrs::is_cfg_test;
use super::source::SourceFile;
use super::text_edit::TextEdit;

/// Byte ranges of test code: `#[cfg(test)]` modules, or the whole file under `tests/`.
pub fn test_ranges(file: &SourceFile, ast: &syn::File) -> Vec<(usize, usize)> {
    if file.is_test_file() {
        return vec![(0, file.text.len())];
    }
    let mut out = Vec::new();
    collect_ranges(&ast.items, file, &mut out);
    out
}

fn collect_ranges(items: &[Item], file: &SourceFile, out: &mut Vec<(usize, usize)>) {
    let modules = items.iter().filter_map(|item| match item {
        Item::Mod(m) => m.content.as_ref().map(|(brace, inner)| (m, brace, inner)),
        _ => None,
    });
    for (m, brace, inner) in modules {
        if is_cfg_test(&m.attrs) {
            out.push((
                file.offset(m.mod_token.span.start()),
                file.offset(brace.span.close().end()),
            ));
        } else {
            collect_ranges(inner, file, out);
        }
    }
}

/// The literal with the JSON key `wrong` replaced by `right`, when it holds it: a literal that
/// is exactly `"wrong"`, or `"wrong":` inside a raw or escaped string.
fn renamed_literal(repr: &str, wrong: &str, right: &str) -> Option<String> {
    let replaced = if repr == format!("\"{wrong}\"") {
        format!("\"{right}\"")
    } else if repr.starts_with('r') {
        repr.replace(&format!("\"{wrong}\":"), &format!("\"{right}\":"))
    } else if repr.starts_with('"') {
        repr.replace(&format!("\\\"{wrong}\\\":"), &format!("\\\"{right}\\\":"))
    } else {
        return None;
    };
    (replaced != repr).then_some(replaced)
}

/// Edits that replace the JSON key `wrong` with `right` in the string literals of test code.
pub fn rename_json_key(
    file: &SourceFile,
    ast: &syn::File,
    wrong: &str,
    right: &str,
) -> Result<Vec<TextEdit>, String> {
    let ranges = test_ranges(file, ast);
    if ranges.is_empty() {
        return Ok(Vec::new());
    }
    let mut edits = Vec::new();
    let mut stack: Vec<TokenTree> = file.tokens()?.into_iter().collect();
    while let Some(tree) = stack.pop() {
        match tree {
            TokenTree::Group(g) => stack.extend(g.stream()),
            TokenTree::Literal(lit) => {
                let start = file.offset(lit.span().start());
                let end = file.offset(lit.span().end());
                let in_tests = ranges.iter().any(|(s, e)| start >= *s && end <= *e);
                if let Some(text) = in_tests
                    .then(|| renamed_literal(&file.text[start..end], wrong, right))
                    .flatten()
                {
                    edits.push(TextEdit::replace(start, end, text));
                }
            }
            _ => {}
        }
    }
    Ok(edits)
}
