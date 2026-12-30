use std::collections::HashSet;
use std::path::Path;

use serde_json::Value;

use super::*;

/// Weak masculine nouns and their form outside the Nominativ singular (*den Jungen*).
const WEAK_NOUNS: [(&str, &str); 16] = [
    ("Junge", "Jungen"),
    ("Herr", "Herrn"),
    ("Kollege", "Kollegen"),
    ("Nachbar", "Nachbarn"),
    ("Kunde", "Kunden"),
    ("Mensch", "Menschen"),
    ("Student", "Studenten"),
    ("Name", "Namen"),
    ("Polizist", "Polizisten"),
    ("Tourist", "Touristen"),
    ("Patient", "Patienten"),
    ("Praktikant", "Praktikanten"),
    ("Präsident", "Präsidenten"),
    ("Neffe", "Neffen"),
    ("Bär", "Bären"),
    ("Löwe", "Löwen"),
];

#[test]
fn the_tables() {
    let row = |cue: &str, case: Case| -> Vec<String> {
        Gender::ALL.iter().map(|&gender| form(cue, case, gender).unwrap_or_else(|| "–".into())).collect()
    };
    assert_eq!(row("der", Case::Dat), ["dem", "der", "dem", "den"]);
    assert_eq!(row("ein", Case::Akk), ["einen", "eine", "ein", "–"]);
    assert_eq!(row("kein", Case::Gen), ["keines", "keiner", "keines", "keiner"]);
    assert_eq!(row("euer", Case::Nom), ["euer", "eure", "euer", "eure"]);
    assert_eq!(row("euer", Case::Dat), ["eurem", "eurer", "eurem", "euren"]);
    assert_eq!(row("dieser", Case::Nom), ["dieser", "diese", "dieses", "diese"]);
    assert_eq!(form("einer", Case::Nom, Gender::Masc), None);
}

#[test]
fn cells_round_trip() {
    for case in Case::ALL {
        for gender in Gender::ALL {
            let cell = Cell { case, gender };
            assert_eq!(Cell::parse(&cell.id()), Some(cell));
        }
    }
    assert_eq!(Cell { case: Case::Dat, gender: Gender::Masc }.id(), "dat.m");
    assert_eq!(Cell::parse("dat"), None);
}

/// The parity cases in `helpers/parity/cases.json` the phone runs too: forms, cases and keys.
#[test]
fn parity_cases() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../helpers/parity/cases.json");
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for case in cases["forms"].as_array().unwrap() {
        let cue = case["cue"].as_str().unwrap();
        let cell = Cell::parse(case["cell"].as_str().unwrap()).unwrap();
        assert_eq!(form(cue, cell.case, cell.gender).as_deref(), case["form"].as_str(), "{case}");
    }
    for case in cases["triggers"].as_array().unwrap() {
        let trigger = Trigger::ALL.into_iter().find(|t| t.id() == case["trigger"]).unwrap();
        assert_eq!(trigger.case().id(), case["case"], "{case}");
        assert_eq!(trigger.group(), case["group"], "{case}");
    }
    for case in cases["filled"].as_array().unwrap() {
        let sentence = Sentence {
            text: case["text"].as_str().unwrap().into(),
            noun: String::new(),
            trigger: Trigger::Subject,
            prep: None,
            verb: None,
            cues: vec![],
            number: Number::Singular,
            en: String::new(),
            level: Level::A1,
        };
        assert_eq!(sentence.filled(case["form"].as_str().unwrap()), case["filled"], "{case}");
    }
}

fn content_problems() -> Vec<String> {
    let content = crate::get();
    let mut problems = Vec::new();
    let mut texts = HashSet::new();
    for sentence in &content.case_sentences {
        let mut fail = |problem: String| problems.push(format!("{}: {problem}", sentence.text));
        if !texts.insert(&sentence.text) {
            fail("appears twice".into());
        }
        let Some(noun) = content.noun(&sentence.noun) else {
            fail(format!("no noun {} in nouns.toml", sentence.noun));
            continue;
        };
        if sentence.number == Number::Plural && noun.plural.is_none() {
            fail(format!("plural, but {} has no plural in nouns.toml", noun.word));
        }

        // The gap, then the noun as written.
        if sentence.text.matches(GAP).count() != 1 {
            fail("needs exactly one ___".into());
        }
        let (before, after) = sentence.split();
        let shown = after.trim_start().split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
        let case = sentence.case();
        let expected: Vec<&str> = match sentence.number {
            Number::Singular if case == Case::Nom => vec![&noun.word],
            Number::Singular => match WEAK_NOUNS.iter().find(|(word, _)| *word == noun.word) {
                Some((_, weak)) => vec![weak],
                None => vec![&noun.word],
            },
            // v2: the plural, with the Dativ -n.
            Number::Plural => vec![noun.plural.as_deref().unwrap_or("")],
        };
        if !expected.contains(&shown) {
            fail(format!("the gap must be followed by {}, not {shown:?}", expected.join(" or ")));
        }

        // A singular that reads as a plural too (den Jungen, die Fenster) is ambiguous with a cue
        // that has a plural, unless the verb agrees with it (the subject, after sein).
        let reads_as_plural = noun.plural.as_deref().is_some_and(|plural| {
            let plural =
                if case == Case::Dat && !plural.ends_with(['n', 's']) { format!("{plural}n") } else { plural.into() };
            sentence.number == Number::Singular && shown == plural
        });
        if reads_as_plural && !matches!(sentence.trigger, Trigger::Subject | Trigger::Predicate) {
            for cue in sentence.cues.iter().filter(|cue| form(cue, case, Gender::Plural).is_some()) {
                fail(format!("{shown} reads as a plural too, so {cue} is ambiguous: offer ein"));
            }
        }

        // The trigger's preposition and verb.
        let words: Vec<String> = sentence.text.split(|c: char| !c.is_alphabetic()).map(str::to_lowercase).collect();
        match (sentence.trigger.prepositions(), &sentence.prep) {
            (Some(allowed), Some(prep)) => {
                if !allowed.contains(&prep.as_str()) {
                    fail(format!("{prep} isn't a preposition for {}", sentence.trigger.id()));
                }
                if !words.contains(prep) {
                    fail(format!("{prep} isn't in the sentence"));
                }
            }
            (Some(_), None) => fail(format!("{} needs a prep", sentence.trigger.id())),
            (None, Some(_)) => fail(format!("{} takes no prep", sentence.trigger.id())),
            (None, None) => {}
        }
        if sentence.trigger.needs_verb() && sentence.verb.is_none() {
            fail(format!("{} needs a verb", sentence.trigger.id()));
        }

        // The cues: known, a form for this case and number, no contraction.
        if sentence.cues.is_empty() {
            fail("has no cues".into());
        }
        let gender = sentence.gender(noun);
        let mut seen = HashSet::new();
        for cue in &sentence.cues {
            if !seen.insert(cue) {
                fail(format!("lists {cue} twice"));
            }
            let Some(form) = form(cue, case, gender) else {
                fail(format!("{cue} has no form for {} {}", case.label(), gender.english()));
                continue;
            };
            if let Some(contracted) = sentence.prep.as_deref().and_then(|prep| contraction(prep, &form)) {
                fail(format!(
                    "{} {form} is said {contracted}: offer ein or kein instead of der",
                    sentence.prep.as_deref().unwrap()
                ));
            }
        }
        if !before.is_empty() && !before.ends_with(' ') {
            fail("needs a space before ___".into());
        }
        if !after.starts_with(' ') {
            fail("needs a space after ___".into());
        }
        if !sentence.text.ends_with(['.', '?', '!']) {
            fail("must end with . ? or !".into());
        }
    }
    problems
}

#[test]
fn sentences_are_consistent() {
    let problems = content_problems();
    assert!(problems.is_empty(), "content/drills/cases.toml:\n{}", problems.join("\n"));
}

#[test]
fn items_and_keys() {
    let content = crate::get();
    assert!(content.case_sentences.len() >= 150, "{} sentences", content.case_sentences.len());
    let keys: HashSet<&str> = content.case_items.iter().map(|item| item.key.as_str()).collect();
    assert_eq!(keys.len(), content.case_items.len());
    let item = &content.case_items[0];
    assert_eq!(content.case_item(&item.key).map(|found| &found.key), Some(&item.key));
    assert_eq!(item.key, key(&content.case_sentences[item.sentence].text, &item.cue));
}

/// Most two-way preposition sentences come as wo/wohin pairs.
#[test]
fn two_way_sentences_are_mostly_pairs() {
    let sentences = &crate::get().case_sentences;
    let two_way: Vec<usize> =
        (0..sentences.len()).filter(|&ix| matches!(sentences[ix].trigger, Trigger::Wo | Trigger::Wohin)).collect();
    let paired = two_way.iter().filter(|&&ix| pair(sentences, ix).is_some()).count();
    assert!(paired * 3 >= two_way.len() * 2, "{paired} of {} two-way sentences are paired", two_way.len());
}
