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
    assert_eq!(check_sentence("sie trinkt morgens tee", accepted), Verdict::Correct);
    assert_eq!(check_sentence("Trinkt sie morgens Tee?", accepted), Verdict::Wrong);
    assert_eq!(check_sentence("komme bin", ["komme, bin"]), Verdict::Correct);
    assert_eq!(check_sentence("Grüße aus Köln", ["Gruesse aus Koeln!"]), Verdict::Correct);
    assert_eq!(check_sentence(" , ", ["Hallo"]), Verdict::Wrong);
}

#[test]
fn meanings() {
    let accepted = ["to kill", "to murder"];
    assert_eq!(check_meaning("kill", accepted), Verdict::Correct);
    assert_eq!(check_meaning("To Murder!", accepted), Verdict::Correct);
    assert_eq!(check_meaning("to teach", accepted), Verdict::Wrong);
    assert_eq!(check_meaning("look after", ["to look after (someone)"]), Verdict::Correct);
    assert_eq!(check_meaning("", accepted), Verdict::Wrong);
}

/// One letter off is often another word, so a near miss is wrong; "I was right" covers real typos.
#[test]
fn near_misses_are_wrong() {
    assert_eq!(check_sentence("Ich habe einen Hund", ["Ich habe keinen Hund."]), Verdict::Wrong);
    assert_eq!(check_sentence("Es ist kalt", ["Er ist kalt."]), Verdict::Wrong);
    assert_eq!(check_sentence("Ich möchte einen Kafee", ["Ich möchte einen Kaffee."]), Verdict::Wrong);
    assert_eq!(check_meaning("house", ["mouse"]), Verdict::Wrong);
    assert_eq!(check_meaning("bear", ["beer"]), Verdict::Wrong);
    assert_eq!(check_meaning("to bake", ["to take"]), Verdict::Wrong);
    assert_eq!(check_meaning("murdr", ["to murder"]), Verdict::Wrong);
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
fn meanings_ignore_fillers_and_punctuation() {
    assert_eq!(check_meaning("take care of", ["to take care of sb"]), Verdict::Correct);
    assert_eq!(check_meaning("an apple", ["apple"]), Verdict::Correct);
    assert_eq!(check_meaning("one's own", ["one's own"]), Verdict::Correct);
    assert_eq!(check_meaning("the", ["the"]), Verdict::Wrong, "an answer of only fillers is empty");
    assert_eq!(check_meaning("to", ["to go"]), Verdict::Wrong);
}
