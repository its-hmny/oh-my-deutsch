use super::*;

#[test]
fn forms() {
    assert_eq!(check_form("Ging", ["ging"]), Verdict::Correct);
    assert_eq!(check_form("ass", ["aß"]), Verdict::Correct);
    assert_eq!(check_form("fing  an", ["fing an"]), Verdict::Correct);
    assert_eq!(check_form("sendete", ["sandte", "sendete"]), Verdict::Correct);
    assert_eq!(check_form("gang", ["ging"]), Verdict::Wrong);
    assert_eq!(check_form("", ["ging"]), Verdict::Wrong);
}

#[test]
fn words() {
    let check = |answer, articles: &[&str], accepted: &[&str]| check_word(answer, articles, accepted.iter().copied());
    let right = WordCheck { verdict: Verdict::Correct, wrong_article: false };
    assert_eq!(check("Hund", &["der"], &["Hund"]), right);
    assert_eq!(check("der  hund", &["der"], &["Hund"]), right);
    assert_eq!(check("Die Deutsche", &["der", "die"], &["Deutsche"]), right);
    assert_eq!(check("die Hund", &["der"], &["Hund"]), WordCheck { verdict: Verdict::Wrong, wrong_article: true });
    assert_eq!(check("der Katze", &["die"], &["Hund"]), WordCheck { verdict: Verdict::Wrong, wrong_article: false });
    assert_eq!(check("Muetze", &["die"], &["Mütze"]), right);
    assert_eq!(check("der beste Freund", &[], &["der beste Freund"]), right);
    assert_eq!(check("gerne", &[], &["gern", "gerne"]), right);
    assert_eq!(check("der", &["der"], &["Hund"]).verdict, Verdict::Wrong);
}

#[test]
fn sentences() {
    let accepted = ["Morgens trinkt sie Tee.", "Sie trinkt morgens Tee."];
    assert_eq!(check_sentence("sie trinkt morgens tee", accepted, false), Verdict::Correct);
    assert_eq!(check_sentence("Trinkt sie morgens Tee?", accepted, false), Verdict::Wrong);
    assert_eq!(check_sentence("komme bin", ["komme, bin"], false), Verdict::Correct);
    assert_eq!(
        check_sentence("Ich möchte einen Kafee, bitte", ["Ich möchte einen Kaffee, bitte."], true),
        Verdict::Close { expected: "Ich möchte einen Kaffee, bitte.".into() }
    );
    assert_eq!(check_sentence("Ich möchte einen Kafee", ["Ich möchte einen Kaffee."], false), Verdict::Wrong);
}

#[test]
fn meanings() {
    let accepted = ["to kill", "to murder"];
    assert_eq!(check_meaning("kill", accepted), Verdict::Correct);
    assert_eq!(check_meaning("To Murder!", accepted), Verdict::Correct);
    assert_eq!(check_meaning("murdr", accepted), Verdict::Close { expected: "to murder".into() });
    assert_eq!(check_meaning("to teach", accepted), Verdict::Wrong);
    assert_eq!(check_meaning("look after", ["to look after (someone)"]), Verdict::Correct);
    assert_eq!(check_meaning("", accepted), Verdict::Wrong);
}

#[test]
fn partizip2() {
    let check = |answer, auxiliary| check_partizip2(answer, auxiliary, ["gegangen"]);
    assert_eq!(check("gegangen", Auxiliary::Sein), (true, None));
    assert_eq!(check("ist gegangen", Auxiliary::Sein), (true, Some(true)));
    assert_eq!(check("  Ist  gegangen ", Auxiliary::Sein), (true, Some(true)));
    assert_eq!(check("hat gegangen", Auxiliary::Sein), (true, Some(false)));
    assert_eq!(check("ist gegangen", Auxiliary::Haben), (true, Some(false)));
    assert_eq!(check("hat gegangen", Auxiliary::Both), (true, Some(true)));
    assert_eq!(check("ist gegangt", Auxiliary::Sein), (false, Some(true)));
    assert_eq!(check("ist", Auxiliary::Sein), (false, None));
    assert_eq!(check("", Auxiliary::Sein), (false, None));
    assert_eq!(check_partizip2("hat gesendet", Auxiliary::Haben, ["gesandt", "gesendet"]), (true, Some(true)));
}

#[test]
fn meaning_typo_budget_grows_with_length() {
    // Up to three letters: no typos.
    assert_eq!(check_meaning("ca", ["cat"]), Verdict::Wrong);
    // Four to seven: one.
    assert_eq!(check_meaning("teh", ["to tea"]), Verdict::Wrong);
    assert_eq!(check_meaning("frend", ["friend"]), Verdict::Close { expected: "friend".into() });
    assert_eq!(check_meaning("frnd", ["friend"]), Verdict::Wrong);
    // Eight or more: two.
    assert_eq!(check_meaning("hapyness", ["happiness"]), Verdict::Close { expected: "happiness".into() });
    assert_eq!(check_meaning("hapynes", ["happiness"]), Verdict::Wrong);
    // The budget follows the accepted meaning, after "to" and fillers are dropped.
    assert_eq!(check_meaning("run", ["to run"]), Verdict::Correct);
    assert_eq!(check_meaning("rum", ["to run"]), Verdict::Wrong);
}

#[test]
fn closest_meaning_is_reported() {
    let accepted = ["to borrow", "to lend"];
    assert_eq!(check_meaning("borow", accepted), Verdict::Close { expected: "to borrow".into() });
    assert_eq!(check_meaning("lent", accepted), Verdict::Close { expected: "to lend".into() });
    // An exact match wins over a closer typo found earlier.
    assert_eq!(check_meaning("lend", ["to land", "to lend"]), Verdict::Correct);
}

#[test]
fn meanings_ignore_fillers_and_punctuation() {
    assert_eq!(check_meaning("take care of", ["to take care of sb"]), Verdict::Correct);
    assert_eq!(check_meaning("an apple", ["apple"]), Verdict::Correct);
    assert_eq!(check_meaning("one's own", ["one's own"]), Verdict::Correct);
    assert_eq!(check_meaning("the", ["the"]), Verdict::Wrong, "an answer of only fillers is empty");
    assert_eq!(check_meaning("to", ["to go"]), Verdict::Wrong);
}

#[test]
fn sentence_typo_budget_is_one_per_ten_letters() {
    let long = "Am Wochenende fahren wir mit dem Zug nach Hamburg."; // 42 letters and spaces: budget 4.
    assert!(matches!(
        check_sentence("Am Wochenende faren wir mit dem Zug nach Hambrg", [long], true),
        Verdict::Close { .. }
    ));
    assert_eq!(check_sentence("Am Wohenende faren wir mit dm Zug nah Hambrg", [long], true), Verdict::Wrong);
    // At most four, however long the sentence.
    let longer = "Am Wochenende fahren wir mit dem Zug nach Hamburg und besuchen unsere Großeltern.";
    assert_eq!(
        check_sentence("Am Wohenende faren wir mit dm Zug nah Hamburg und besuchen unsere Grosseltrn", [longer], true),
        Verdict::Wrong
    );
    // Umlauts typed as ae/oe/ue aren't typos.
    assert_eq!(check_sentence("Grüße aus Köln", ["Gruesse aus Koeln!"], false), Verdict::Correct);
}
