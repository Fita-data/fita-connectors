//! The fields and enums of a Rust file, with the JSON names serde gives them and the positions
//! needed to edit them. Built with a `syn` visitor.

use std::path::PathBuf;

use proc_macro2::{LineColumn, Span};
use syn::visit::{self, Visit};
use syn::{Fields, ItemEnum, ItemMod, ItemStruct, Visibility};

use super::case::CaseConvention;
use super::serde_attrs::{is_cfg_test, SerdeAttrs};
use super::source::SourceFile;

#[derive(Debug, Clone)]
pub struct FieldInfo {
    pub file: PathBuf,
    /// `Type` or `Type::Variant`.
    pub owner: String,
    pub ident: String,
    /// The key serde writes for it.
    pub serialized: String,
    pub line: usize,
    /// Where a new attribute goes: after the existing ones, before the visibility or the name.
    pub insert_at: LineColumn,
    /// The string of an existing `rename`, to replace instead of adding one.
    pub rename_lit: Option<Span>,
    pub in_test: bool,
}

#[derive(Debug, Clone)]
pub struct EnumInfo {
    pub file: PathBuf,
    pub name: String,
    /// (identifier, serialized name) of each variant.
    pub variants: Vec<(String, String)>,
    /// Only unit variants without discriminants, like `enum Mode { Append, Overwrite }`.
    pub unit_only: bool,
    pub rename_all: Option<&'static dyn CaseConvention>,
    pub close_brace: LineColumn,
    pub last_variant_end: Option<LineColumn>,
    pub trailing_comma: bool,
    /// Line of the first variant, or of its first attribute.
    pub first_variant_line: Option<usize>,
    pub line: usize,
    pub in_test: bool,
}

impl EnumInfo {
    /// Whether the enum serializes to exactly these values, in any order.
    pub fn accepts_exactly(&self, values: &[String]) -> bool {
        let mut have: Vec<&str> = self.variants.iter().map(|(_, s)| s.as_str()).collect();
        let mut want: Vec<&str> = values.iter().map(String::as_str).collect();
        have.sort_unstable();
        want.sort_unstable();
        have == want
    }
}

#[derive(Debug, Default)]
pub struct RustModel {
    pub fields: Vec<FieldInfo>,
    pub enums: Vec<EnumInfo>,
}

impl RustModel {
    pub fn of(file: &SourceFile, ast: &syn::File) -> Self {
        let mut collector = Collector {
            file: file.path.clone(),
            in_test: file.is_test_file(),
            model: RustModel::default(),
        };
        collector.visit_file(ast);
        collector.model
    }
}

struct Collector {
    file: PathBuf,
    in_test: bool,
    model: RustModel,
}

fn strip_raw(ident: &syn::Ident) -> String {
    let s = ident.to_string();
    s.strip_prefix("r#").map(String::from).unwrap_or(s)
}

impl Collector {
    fn field(&mut self, owner: String, f: &syn::Field, rule: Option<&'static dyn CaseConvention>) {
        let Some(ident) = &f.ident else { return };
        let attrs = SerdeAttrs::parse(&f.attrs);
        if attrs.no_key {
            return;
        }
        let name = strip_raw(ident);
        let serialized = match (&attrs.rename, rule) {
            (Some((r, _)), _) => r.clone(),
            (None, Some(rule)) => rule.field(&name),
            (None, None) => name.clone(),
        };
        let insert_at = match &f.vis {
            Visibility::Public(p) => p.span.start(),
            Visibility::Restricted(r) => r.pub_token.span.start(),
            Visibility::Inherited => ident.span().start(),
        };
        self.model.fields.push(FieldInfo {
            file: self.file.clone(),
            owner,
            ident: name,
            serialized,
            line: ident.span().start().line,
            insert_at,
            rename_lit: attrs.rename.map(|(_, span)| span),
            in_test: self.in_test,
        });
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_mod(&mut self, m: &'ast ItemMod) {
        let outer = self.in_test;
        self.in_test |= is_cfg_test(&m.attrs);
        visit::visit_item_mod(self, m);
        self.in_test = outer;
    }

    fn visit_item_struct(&mut self, s: &'ast ItemStruct) {
        let rule = SerdeAttrs::parse(&s.attrs).rename_all;
        if let Fields::Named(named) = &s.fields {
            for f in &named.named {
                self.field(s.ident.to_string(), f, rule);
            }
        }
        visit::visit_item_struct(self, s);
    }

    fn visit_item_enum(&mut self, e: &'ast ItemEnum) {
        let container = SerdeAttrs::parse(&e.attrs);
        let mut variants = Vec::new();
        let mut unit_only = true;
        for v in &e.variants {
            let attrs = SerdeAttrs::parse(&v.attrs);
            let ident = strip_raw(&v.ident);
            let serialized = match (&attrs.rename, container.rename_all) {
                (Some((r, _)), _) => r.clone(),
                (None, Some(rule)) => rule.variant(&ident),
                (None, None) => ident.clone(),
            };
            variants.push((ident, serialized));
            unit_only &= v.discriminant.is_none() && matches!(v.fields, Fields::Unit);
            if let Fields::Named(named) = &v.fields {
                let rule = attrs.rename_all.or(container.rename_all_fields);
                for f in &named.named {
                    self.field(format!("{}::{}", e.ident, v.ident), f, rule);
                }
            }
        }
        self.model.enums.push(EnumInfo {
            file: self.file.clone(),
            name: e.ident.to_string(),
            variants,
            unit_only,
            rename_all: container.rename_all,
            close_brace: e.brace_token.span.close().start(),
            last_variant_end: e.variants.last().map(|v| v.ident.span().end()),
            trailing_comma: e.variants.trailing_punct(),
            first_variant_line: e.variants.first().map(|v| {
                v.attrs
                    .first()
                    .map(|a| a.pound_token.span.start().line)
                    .unwrap_or_else(|| v.ident.span().start().line)
            }),
            line: e.ident.span().start().line,
            in_test: self.in_test,
        });
        visit::visit_item_enum(self, e);
    }
}
