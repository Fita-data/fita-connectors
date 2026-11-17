//! What the `#[serde(...)]` attributes of an item say about its JSON names.

use proc_macro2::Span;
use syn::meta::ParseNestedMeta;
use syn::{Attribute, LitStr, Token};

use super::case::{case_convention, CaseConvention};

#[derive(Debug, Default)]
pub struct SerdeAttrs {
    /// `rename = "x"` or `rename(serialize = "x")`, with the span of the string.
    pub rename: Option<(String, Span)>,
    pub rename_all: Option<&'static dyn CaseConvention>,
    pub rename_all_fields: Option<&'static dyn CaseConvention>,
    /// `flatten`, `skip` or `skip_serializing`: the field has no key of its own.
    pub no_key: bool,
}

impl SerdeAttrs {
    /// Reads every `#[serde(...)]` in `attrs`. Parts it does not understand are ignored.
    pub fn parse(attrs: &[Attribute]) -> Self {
        let mut out = Self::default();
        for attr in attrs.iter().filter(|a| a.path().is_ident("serde")) {
            let _ = attr.parse_nested_meta(|meta| out.read(meta));
        }
        out
    }

    fn read(&mut self, meta: ParseNestedMeta) -> syn::Result<()> {
        let path = &meta.path;
        if path.is_ident("rename") {
            if let Some(lit) = serialize_name(&meta)? {
                self.rename = Some((lit.value(), lit.span()));
            }
        } else if path.is_ident("rename_all") {
            self.rename_all = serialize_name(&meta)?.and_then(|l| case_convention(&l.value()));
        } else if path.is_ident("rename_all_fields") {
            self.rename_all_fields =
                serialize_name(&meta)?.and_then(|l| case_convention(&l.value()));
        } else {
            self.no_key |= ["flatten", "skip", "skip_serializing"]
                .iter()
                .any(|k| path.is_ident(k));
            skip(meta)?;
        }
        Ok(())
    }
}

/// Consumes the value of an attribute part we do not read: `= expr` or `(...)`.
fn skip(meta: ParseNestedMeta) -> syn::Result<()> {
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<syn::Expr>()?;
    } else if meta.input.peek(syn::token::Paren) {
        meta.parse_nested_meta(skip)?;
    }
    Ok(())
}

/// `"x"` or `(serialize = "x", ...)` after `rename` or `rename_all`.
fn serialize_name(meta: &ParseNestedMeta) -> syn::Result<Option<LitStr>> {
    if meta.input.peek(Token![=]) {
        return Ok(Some(meta.value()?.parse::<LitStr>()?));
    }
    let mut found = None;
    meta.parse_nested_meta(|inner| {
        if inner.path.is_ident("serialize") {
            found = Some(inner.value()?.parse::<LitStr>()?);
            Ok(())
        } else {
            skip(inner)
        }
    })?;
    Ok(found)
}

/// Whether `#[cfg(...)]` among `attrs` mentions `test`, like `cfg(test)` or `cfg(all(test, unix))`.
pub fn is_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg")
            && a.meta.require_list().is_ok_and(|l| {
                l.tokens
                    .to_string()
                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|t| t == "test")
            })
    })
}
