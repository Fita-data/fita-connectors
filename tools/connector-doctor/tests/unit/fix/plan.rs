use connector_doctor::fix::plan::{FixPlan, TextTarget};
use serde_json::Value;

#[test]
fn descriptions() {
    let plans = [
        FixPlan::RenameSerdeKey {
            wrong: "a_b".into(),
            right: "aB".into(),
            seen_at: "here".into(),
        },
        FixPlan::AddEnumVariants {
            known: vec![],
            missing: vec!["x".into(), "y".into()],
            official: "E".into(),
        },
        FixPlan::SpecSet {
            pointer: "/p".into(),
            key: "k".into(),
            value: Value::Bool(true),
        },
        FixPlan::WriteFile {
            path: "f".into(),
            contents: String::new(),
            reason: "r".into(),
        },
        FixPlan::Replace {
            path: "f".into(),
            old: "o".into(),
            new: "n".into(),
            reason: "r".into(),
        },
        FixPlan::AddWorkspaceMember { member: "m".into() },
    ];
    let text: Vec<String> = plans.iter().map(FixPlan::describe).collect();
    assert!(text[0].contains("`a_b` to `aB` (here)"));
    assert!(text[1].contains("`x`, `y`") && text[1].contains("`E`"));
    assert_eq!(text[2], "Set `k: true` on `/p` in the spec");
    assert_eq!(text[3], "Write f (r)");
    assert_eq!(text[4], "Edit f (r)");
    assert!(text[5].contains("`m`"));
    let several = FixPlan::Several(vec![
        plans[3].clone(),
        FixPlan::Several(vec![plans[4].clone()]),
    ]);
    assert_eq!(several.describe(), "Write f (r); Edit f (r)");
    assert_eq!(
        several.steps(),
        vec![&plans[3], &plans[4]],
        "nested plans are flattened"
    );
}

#[test]
fn text_answers_become_plans() {
    let spec = TextTarget::Spec {
        pointer: "/p".into(),
        key: "description".into(),
    };
    assert_eq!(
        spec.plan("Hi"),
        FixPlan::SpecSet {
            pointer: "/p".into(),
            key: "description".into(),
            value: "Hi".into()
        }
    );
    let placeholder = TextTarget::Placeholder {
        paths: vec!["a".into(), "b".into()],
        placeholder: "TODO".into(),
    };
    assert_eq!(placeholder.plan("x").steps().len(), 2);
}
