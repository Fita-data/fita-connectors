use connector_doctor::rust::model::RustModel;
use connector_doctor::rust::source::SourceFile;

fn model(text: &str) -> RustModel {
    let file = SourceFile::new("lib.rs".into(), text.into());
    RustModel::of(&file, &file.parse().unwrap())
}

#[test]
fn serde_attribute_shapes() {
    let m = model(
        r#"
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct A {
    pub(crate) record_count: u8,
    #[serde(rename(serialize = "X", deserialize = "x"))]
    renamed: u8,
    #[serde(flatten)]
    rest: Map,
    #[serde(skip)]
    hidden: u8,
    #[serde(default, with = "m", bound(serialize = "T: Clone"))]
    r#type: u8,
}
#[serde(tag = "t", rename_all_fields = "camelCase")]
enum B {
    One { inner_field: u8 },
    #[serde(rename_all = "UPPERCASE")]
    Two { other_field: u8 },
    Three(u8),
}
enum C { A = 1, B = 2 }
mod outer {
    mod inner {
        struct D { nested_key: u8 }
    }
}
fn body() {
    struct InFunction { local_key: u8 }
}
"#,
    );
    let names: Vec<(&str, &str)> = m
        .fields
        .iter()
        .map(|f| (f.ident.as_str(), f.serialized.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("record_count", "recordCount"),
            ("renamed", "X"),
            ("type", "type"),
            ("inner_field", "innerField"),
            ("other_field", "OTHER_FIELD"),
            ("nested_key", "nested_key"),
            ("local_key", "local_key"),
        ]
    );
    assert!(
        m.enums.iter().all(|e| !e.unit_only),
        "B has fields and C has discriminants"
    );
}

#[test]
fn test_code_is_marked() {
    let m = model("struct A { a: u8 }\n#[cfg(all(test, unix))]\nmod tests { struct B { b: u8 } enum E { X } }\nmod other;\nstruct T(u8);\n");
    let in_test: Vec<(&str, bool)> = m
        .fields
        .iter()
        .map(|f| (f.ident.as_str(), f.in_test))
        .collect();
    assert_eq!(in_test, [("a", false), ("b", true)]);
    assert!(m.enums[0].in_test);
}

#[test]
fn enums_accept_values_in_any_order() {
    let m = model("#[serde(rename_all = \"snake_case\")]\nenum Mode { Append, AppendDedup }\n");
    let e = &m.enums[0];
    assert!(e.accepts_exactly(&["append_dedup".into(), "append".into()]));
    assert!(!e.accepts_exactly(&["append".into()]));
    assert!(e.unit_only);
    assert_eq!(e.rename_all.map(|r| r.name()), Some("snake_case"));
    assert_eq!(format!("{:?}", e.rename_all), "Some(snake_case)");
}
