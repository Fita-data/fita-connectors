use std::io::Cursor;

use connector_doctor::finding::{Finding, Location};
use connector_doctor::fix::plan::{Choice, Decision, DecisionKind, FixPlan, TextTarget};
use connector_doctor::prompt::{InputMode, Prompter};

fn prompter(mode: InputMode, answers: &str) -> Prompter {
    Prompter::new(
        mode,
        Box::new(Cursor::new(answers.to_string())),
        Box::new(std::io::sink()),
    )
}

fn choose() -> Decision {
    Decision {
        question: "Pick".into(),
        kind: DecisionKind::Choose(vec![Choice {
            label: "Only".into(),
            plan: Some(FixPlan::AddWorkspaceMember { member: "x".into() }),
        }]),
    }
}

#[test]
fn modes() {
    assert!(prompter(InputMode::Always, "").interactive());
    assert!(!prompter(InputMode::Never, "").interactive());
    assert!(!Prompter::stdio(InputMode::Never).interactive());
    // Depends on how the tests run; only check that it answers.
    let _ = prompter(InputMode::Auto, "").interactive();
    assert_eq!(
        prompter(InputMode::Never, "1\n").ask(&Finding::error("S004", "t"), &choose()),
        None
    );
}

#[test]
fn answers() {
    let f = Finding::error("S004", "t").location(Some(Location {
        file: "a.rs".into(),
        line: Some(3),
    }));
    let mut p = prompter(InputMode::Always, "1\n0\nx\n");
    assert!(p.ask(&f, &choose()).is_some());
    assert_eq!(p.ask(&f, &choose()), None, "0 is no option");
    assert_eq!(p.ask(&f, &choose()), None, "not a number");
    assert_eq!(p.ask(&f, &choose()), None, "end of input");
    let text = Decision {
        question: "Name?".into(),
        kind: DecisionKind::Text {
            hint: "h".into(),
            target: TextTarget::Spec {
                pointer: "/properties/a".into(),
                key: "description".into(),
            },
        },
    };
    let mut p = prompter(InputMode::Always, "\nSome text\n");
    assert_eq!(p.ask(&f, &text), None, "empty answer");
    assert_eq!(
        p.ask(&f, &text),
        Some(FixPlan::SpecSet {
            pointer: "/properties/a".into(),
            key: "description".into(),
            value: "Some text".into()
        })
    );
}
