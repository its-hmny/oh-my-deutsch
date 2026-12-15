use super::*;
use serde_json::json;

fn issue(original: &str) -> Issue {
    Issue {
        original: original.into(),
        suggestion: String::new(),
        category: Category::Case,
        severity: Severity::Error,
        explanation_de: String::new(),
        explanation_en: String::new(),
        lemma: None,
    }
}

#[test]
fn locates_issues() {
    let text = "Gestern habe ich ins Kino gegangen und ein Kaffee getrunken, ein Kuchen auch.";
    let issues = [issue("habe … gegangen"), issue("ein"), issue("ein"), issue("kino"), issue("Tee")];
    let found = locate(text, &issues);
    let words = |ranges: &Vec<Range<usize>>| ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>();
    assert_eq!(words(&found[0]), ["habe", "gegangen"]);
    // Two identical issues claim different occurrences.
    assert_eq!(found[1], vec![39..42]);
    assert_eq!(found[2], vec![61..64]);
    assert_eq!(words(&found[3]), ["Kino"]);
    assert!(found[4].is_empty());
}

#[test]
fn parses_tutor_output() {
    let feedback = parse_tutor_output(json!({
        "kind": "feedback",
        "verdict": "errors",
        "corrected": "Ich möchte einen Kaffee.",
        "natural": "",
        "issues": [{
            "original": "ein", "suggestion": "einen", "category": "case", "severity": "error",
            "explanation_de": "Akkusativ.", "explanation_en": "Accusative.", "lemma": "Kaffee"
        }]
    }))
    .unwrap();
    let TutorOutput::Feedback(feedback) = feedback else { panic!("not feedback") };
    assert_eq!(feedback.verdict(), Verdict::Errors);
    assert_eq!(feedback.natural, None);
    assert_eq!(Feedback::from_json(&feedback.to_json()), Some(feedback));

    let help = parse_tutor_output(json!({ "kind": "help", "german": "mit Hafermilch" })).unwrap();
    assert!(matches!(help, TutorOutput::Help(Help { german, .. }) if german == "mit Hafermilch"));

    assert!(parse_tutor_output(json!({ "kind": "feedback" })).is_err());
}

#[test]
fn located_feedback_keeps_a_span_list_per_issue() {
    let feedback = Feedback { corrected: String::new(), natural: None, issues: vec![issue("ein"), issue("Tee")] };
    let located = Located::new("Ich möchte ein Kaffee.", feedback);
    assert_eq!(located.spans, vec![vec![12..15], vec![]]);
}

#[test]
fn tidy_drops_issues_that_change_nothing_or_are_missing() {
    let with = |original: &str, suggestion: &str| Issue { suggestion: suggestion.into(), ..issue(original) };
    let feedback = Feedback {
        corrected: "Ich trinke einen Kaffee.".into(),
        natural: Some("Ich trinke einen Kaffee.".into()),
        issues: vec![with("ein", "einen"), with("trinke", "trinke"), with("Tee", "Kaffee"), with("ein", "einen")],
    };
    let tidy = feedback.tidy("Ich trinke ein Kaffee und ein Kuchen.");
    assert_eq!(tidy.issues, [with("ein", "einen"), with("ein", "einen")]);
    assert_eq!(tidy.natural, None);
}

#[test]
fn an_empty_lemma_is_none() {
    let value = json!({
        "kind": "feedback",
        "corrected": "Hallo!",
        "issues": [{ "original": "Halo", "suggestion": "Hallo", "category": "spelling", "severity": "error",
                     "explanation_de": "", "explanation_en": "", "lemma": " " }],
        "natural": ""
    });
    let Ok(TutorOutput::Feedback(feedback)) = parse_tutor_output(value) else { panic!("not feedback") };
    assert_eq!(feedback.issues[0].lemma, None);
    assert_eq!(feedback.natural, None);
}
