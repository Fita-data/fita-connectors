use connector_doctor::fix::fixers::add_variants;

use crate::support::temp_file;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

#[test]
fn adds_the_missing_values_with_a_trailing_comma() {
    let text =
        "#[serde(rename_all = \"snake_case\")]\npub enum Mode {\n    Append,\n    Overwrite\n}\n";
    let (_d, p) = temp_file("lib.rs", text);
    let edits = add_variants(
        std::slice::from_ref(&p),
        &strings(&["append", "overwrite"]),
        &strings(&["soft_delete", "update"]),
    )
    .unwrap();
    let after = &edits[0].after;
    assert!(
        after.contains("    Append,\n    Overwrite,\n    SoftDelete,\n    Update,\n}"),
        "{after}"
    );
    syn::parse_file(after).unwrap();
}

#[test]
fn renames_when_the_convention_does_not_give_the_value_and_avoids_name_clashes() {
    let text = "#[serde(rename_all = \"lowercase\")]\nenum M { Append, #[serde(rename = \"upd\")] Update }\n";
    let (_d, p) = temp_file("lib.rs", text);
    let edits = add_variants(
        std::slice::from_ref(&p),
        &strings(&["append", "upd"]),
        &strings(&["soft_delete", "update"]),
    )
    .unwrap();
    let after = &edits[0].after;
    assert!(
        after.contains("#[serde(rename = \"soft_delete\")]"),
        "{after}"
    );
    assert!(after.contains("Update_,"), "{after}");
    syn::parse_file(after).unwrap();
}

#[test]
fn enums_with_attributes_empty_enums_and_no_convention() {
    let text = "enum Plain {\n    #[doc = \"first\"]\n    Append,\n}\nenum Empty {}\n";
    let (_d, p) = temp_file("lib.rs", text);
    let edits = add_variants(
        std::slice::from_ref(&p),
        &strings(&["Append"]),
        &strings(&["Update"]),
    )
    .unwrap();
    assert!(
        edits[0].after.contains("    Append,\n    Update,\n}"),
        "{}",
        edits[0].after
    );
    let edits = add_variants(std::slice::from_ref(&p), &[], &strings(&["One"])).unwrap();
    assert!(
        edits[0].after.contains("enum Empty {\n    One,\n}"),
        "{}",
        edits[0].after
    );
}

#[test]
fn refuses_ambiguous_missing_and_unparsable_enums() {
    let (_d, p) = temp_file("lib.rs", "enum A { X, Y }\nenum B { X, Y }\n");
    let e = add_variants(
        std::slice::from_ref(&p),
        &strings(&["X", "Y"]),
        &strings(&["Z"]),
    )
    .unwrap_err();
    assert!(e.contains("Several Rust enums"), "{e}");
    let e = add_variants(std::slice::from_ref(&p), &strings(&["Q"]), &strings(&["Z"])).unwrap_err();
    assert!(e.contains("No Rust enum accepts exactly `Q`"), "{e}");
    let (_e, bad) = temp_file("lib.rs", "fn (");
    let e = add_variants(std::slice::from_ref(&bad), &strings(&["x"]), &[]).unwrap_err();
    assert!(e.contains("Skipped files: Cannot parse"), "{e}");
}
