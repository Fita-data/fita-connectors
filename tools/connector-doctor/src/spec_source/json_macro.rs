//! `json!` blocks parsed into a small tree that keeps the source positions of every value, so
//! a key can be inserted or replaced without touching the rest of the block.

use proc_macro2::{Delimiter, Group, LineColumn, Spacing, TokenStream, TokenTree};
use serde_json::Value;

use crate::rust::source::SourceFile;
use crate::rust::text_edit::TextEdit;

#[derive(Debug, Clone)]
pub enum JNode {
    Object {
        start: LineColumn,
        open_end: LineColumn,
        close_end: LineColumn,
        entries: Vec<JEntry>,
    },
    Array {
        start: LineColumn,
        close_end: LineColumn,
        items: Vec<JNode>,
    },
    /// A literal or a Rust expression.
    Other {
        start: LineColumn,
        end: LineColumn,
        tokens: Vec<TokenTree>,
    },
}

#[derive(Debug, Clone)]
pub struct JEntry {
    pub key: String,
    pub key_start: LineColumn,
    pub value: JNode,
}

impl JNode {
    pub fn start(&self) -> LineColumn {
        match self {
            JNode::Object { start, .. }
            | JNode::Array { start, .. }
            | JNode::Other { start, .. } => *start,
        }
    }

    pub fn end(&self) -> LineColumn {
        match self {
            JNode::Object { close_end, .. } | JNode::Array { close_end, .. } => *close_end,
            JNode::Other { end, .. } => *end,
        }
    }

    /// The JSON the block produces, with Rust expressions as `null`.
    pub fn to_value(&self) -> Value {
        match self {
            JNode::Object { entries, .. } => Value::Object(
                entries
                    .iter()
                    .map(|e| (e.key.clone(), e.value.to_value()))
                    .collect(),
            ),
            JNode::Array { items, .. } => Value::Array(items.iter().map(JNode::to_value).collect()),
            JNode::Other { tokens, .. } => literal_value(tokens),
        }
    }

    /// The node at a JSON pointer.
    pub fn get(&self, pointer: &str) -> Option<&JNode> {
        pointer.split('/').skip(1).try_fold(self, |node, segment| {
            let segment = segment.replace("~1", "/").replace("~0", "~");
            match node {
                JNode::Object { entries, .. } => {
                    entries.iter().find(|e| e.key == segment).map(|e| &e.value)
                }
                JNode::Array { items, .. } => items.get(segment.parse::<usize>().ok()?),
                JNode::Other { .. } => None,
            }
        })
    }

    /// The edit that sets `key` to `value` on this object, keeping the block's layout: the value
    /// is replaced if the key exists, else a new entry goes first, on its own line when the
    /// entries are on their own lines.
    pub fn set_edit(&self, source: &SourceFile, key: &str, value: &Value) -> Option<TextEdit> {
        let JNode::Object {
            open_end, entries, ..
        } = self
        else {
            return None;
        };
        let text = serde_json::to_string(value).ok()?;
        if let Some(existing) = entries.iter().find(|e| e.key == key) {
            return Some(TextEdit::replace(
                source.offset(existing.value.start()),
                source.offset(existing.value.end()),
                text,
            ));
        }
        let inserted = match entries.first() {
            None => format!("\"{key}\": {text}"),
            Some(first) if first.key_start.line > open_end.line => {
                let indent = source.indent_of_line(first.key_start.line);
                format!("\n{indent}\"{key}\": {text},")
            }
            Some(_) => format!("\"{key}\": {text}, "),
        };
        Some(TextEdit::insert(source.offset(*open_end), inserted))
    }
}

fn literal_value(tokens: &[TokenTree]) -> Value {
    let text: String = tokens.iter().map(ToString::to_string).collect();
    if let Ok(lit) = syn::parse_str::<syn::LitStr>(&text) {
        return Value::String(lit.value());
    }
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

/// Splits a token stream at its top-level commas.
fn split_top_level(stream: TokenStream) -> Vec<Vec<TokenTree>> {
    let mut parts = vec![Vec::new()];
    for tree in stream {
        match &tree {
            TokenTree::Punct(p) if p.as_char() == ',' => parts.push(Vec::new()),
            _ => parts.last_mut().expect("at least one part").push(tree),
        }
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// `"key": value`, or `None` when the key is not a string literal.
fn parse_entry(part: Vec<TokenTree>) -> Option<JEntry> {
    let mut it = part.into_iter();
    let TokenTree::Literal(lit) = it.next()? else {
        return None;
    };
    let key = syn::parse_str::<syn::LitStr>(&lit.to_string())
        .ok()?
        .value();
    match it.next() {
        Some(TokenTree::Punct(p)) if p.as_char() == ':' && p.spacing() == Spacing::Alone => {}
        _ => return None,
    }
    Some(JEntry {
        key,
        key_start: lit.span().start(),
        value: parse_value(it.collect())?,
    })
}

fn parse_object(g: &Group) -> Option<JNode> {
    let entries = split_top_level(g.stream())
        .into_iter()
        .map(parse_entry)
        .collect::<Option<Vec<_>>>()?;
    Some(JNode::Object {
        start: g.span_open().start(),
        open_end: g.span_open().end(),
        close_end: g.span_close().end(),
        entries,
    })
}

fn parse_array(g: &Group) -> Option<JNode> {
    let items = split_top_level(g.stream())
        .into_iter()
        .map(parse_value)
        .collect::<Option<Vec<_>>>()?;
    Some(JNode::Array {
        start: g.span_open().start(),
        close_end: g.span_close().end(),
        items,
    })
}

/// A `json!` value: an object, an array, or anything else as a literal or expression.
fn parse_value(tokens: Vec<TokenTree>) -> Option<JNode> {
    if let [TokenTree::Group(g)] = tokens.as_slice() {
        match g.delimiter() {
            Delimiter::Brace => return parse_object(g),
            Delimiter::Bracket => return parse_array(g),
            Delimiter::Parenthesis | Delimiter::None => {}
        }
    }
    let start = tokens.first()?.span().start();
    let end = tokens.last()?.span().end();
    Some(JNode::Other { start, end, tokens })
}

/// Every `json!(...)` in a file, parsed. Blocks with keys that are not string literals are left
/// out, because they cannot be matched against a spec.
pub fn json_macros(file: &SourceFile) -> Vec<JNode> {
    let Ok(stream) = file.tokens() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut pending = vec![stream];
    while let Some(stream) = pending.pop() {
        let trees: Vec<TokenTree> = stream.into_iter().collect();
        for (i, tree) in trees.iter().enumerate() {
            if let TokenTree::Group(g) = tree {
                pending.push(g.stream());
            }
            // `json` `!` `(...)`: the macro name, the bang, and its arguments.
            let group = match (tree, trees.get(i + 1), trees.get(i + 2)) {
                (TokenTree::Ident(id), Some(TokenTree::Punct(p)), Some(TokenTree::Group(g)))
                    if id == "json" && p.as_char() == '!' =>
                {
                    g
                }
                _ => continue,
            };
            out.extend(parse_value(group.stream().into_iter().collect()));
        }
    }
    out
}
