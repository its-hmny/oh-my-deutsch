use super::*;
use crate::content::lessons::LessonKind;

fn lesson(id: &str, level: Level, topic: Option<&str>, body: &str) -> Lesson {
    Lesson {
        id: id.into(),
        title: id.into(),
        level,
        kind: LessonKind::Vocabulary,
        topic: topic.map(String::from),
        summary: String::new(),
        body: body.into(),
        exercises: Vec::new(),
    }
}

fn words(lessons: Vec<Lesson>) -> Vec<Word> {
    let units = vec![Unit { id: "01".into(), title: "Unit".into(), lessons }];
    from_lessons(&units, &[]).unwrap()
}

#[test]
fn parses_tables() {
    let body = "## Explanation\n\n| Wort | English |\n|--|--|\n| nein | no |\n\n## Wortschatz\n\n\
            | Wort | Artikel | Plural | English |\n|------|---|---|---|\n\
            | Mütze | die | Mützen | (woolly) hat, cap |\n\
            | Leute | die | (nur Plural) | people |\n\
            | WG (Wohngemeinschaft) | die | WGs | shared flat |\n\n\
            | Verb / phrase | English | Gegenteil |\n|---|---|---|\n\
            | tragen (du trägst, er trägt) | to wear; to carry | |\n\
            | gefallen (es gefällt) + Dativ | to please | |\n\
            | gern (oder gerne) | *gladly* | |\n\
            | hell / dunkel | bright / dark | |\n\
            | groß | big, tall | klein |\n\
            | von … bis | from … to | |\n\
            | Was kostet das? | How much is it? | |\n\n## Beispiele\n\n| Wort | English |\n|--|--|\n| ja | yes |\n";
    let words = words(vec![lesson("01/01", Level::A1, Some("body"), body)]);
    let keys: Vec<&str> = words.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(keys, ["Mütze", "Leute", "WG", "tragen", "gefallen", "gern", "hell", "dunkel", "groß"]);

    let muetze = &words[0];
    assert_eq!((muetze.articles.as_slice(), muetze.plural.as_deref()), (&[Article::Die][..], Some("Mützen")));
    assert_eq!(muetze.glosses, ["(woolly) hat, cap"]);
    assert_eq!(muetze.meanings, ["hat", "cap"]);
    assert_eq!((muetze.part, muetze.topics.as_slice()), (PartOfSpeech::Noun, &["body"][..]));
    assert!(words[1].plural_only && words[1].plural.is_none());
    assert_eq!(words[2].note.as_deref(), Some("Wohngemeinschaft"));

    let tragen = &words[3];
    assert_eq!((tragen.part, tragen.note.as_deref()), (PartOfSpeech::Verb, Some("du trägst, er trägt")));
    assert_eq!(tragen.meanings, ["to wear", "to carry"]);
    assert_eq!(words[4].note.as_deref(), Some("es gefällt; + Dativ"));
    assert_eq!(
        (words[5].alternatives.as_slice(), words[5].meanings[0].as_str()),
        (&["gerne".to_string()][..], "gladly")
    );
    assert_eq!((words[7].glosses[0].as_str(), words[7].part), ("dark", PartOfSpeech::Other));
    assert_eq!(words[8].extra, [("Gegenteil".to_string(), "klein".to_string())]);
}

#[test]
fn merges_words_across_lessons() {
    let first = "## Wortschatz\n\n| Verb | English |\n|---|---|\n| nehmen | to take |\n";
    let second = "## Wortschatz\n\n| Verb | English |\n|---|---|\n| nehmen | to take; to have (food) |\n";
    let words = words(vec![
        lesson("01/01", Level::A2, Some("food"), first),
        lesson("01/02", Level::A1, Some("travel"), second),
    ]);
    assert_eq!(words.len(), 1);
    assert_eq!(words[0].meanings, ["to take", "to have"]);
    assert_eq!(words[0].glosses, ["to take", "to take; to have (food)"]);
    assert_eq!(words[0].lessons, ["01/01", "01/02"]);
    assert_eq!((words[0].level, words[0].topics.as_slice()), (Level::A1, &["food", "travel"][..]));
}

#[test]
fn rejects_rows_that_are_not_one_word() {
    for row in [
        "| oft, manchmal | often, sometimes |",
        "| bar / mit Karte zahlen | to pay in cash |",
        "| groß | big – small |",
        "| Herr | Mr / gentleman |",
    ] {
        let body = format!("## Wortschatz\n\n| Wort | English |\n|---|---|\n{row}\n");
        let units =
            vec![Unit { id: "01".into(), title: "U".into(), lessons: vec![lesson("01/01", Level::A1, None, &body)] }];
        assert!(from_lessons(&units, &[]).is_err(), "{row}");
    }
}

#[test]
fn rejects_other_plural_only_markers() {
    let body = "## Wortschatz\n\n| Wort | Artikel | Plural | English |\n|---|---|---|---|\n| Eltern | die | (plural only) | parents |\n";
    let units =
        vec![Unit { id: "01".into(), title: "U".into(), lessons: vec![lesson("01/01", Level::A1, None, body)] }];
    assert!(from_lessons(&units, &[]).is_err());
}

#[test]
fn rejects_a_noun_with_two_plurals() {
    let table = |plural: &str| {
        format!(
            "## Wortschatz\n\n| Wort | Artikel | Plural | English |\n|---|---|---|---|\n| Käse | der | {plural} | cheese |\n"
        )
    };
    for (first, second, ok) in [("–", "–", true), ("Käse", "–", false), ("–", "(nur Plural)", false)] {
        let lessons =
            vec![lesson("01/01", Level::A1, None, &table(first)), lesson("01/02", Level::A1, None, &table(second))];
        let units = vec![Unit { id: "01".into(), title: "U".into(), lessons }];
        assert_eq!(from_lessons(&units, &[]).is_ok(), ok, "{first} and {second}");
    }
}
