use super::*;

const SAMPLE: &str = "+++
title = \"Test\"
level = \"A1\"
kind = \"grammar\"
summary = \"A test lesson.\"
+++

# Intro

Some **markdown**.

## Übungen

### Lücke: Fill in
1. Du ___ Deutsch. (sprechen) → sprichst
2. Ich ___ aus Rom und ___ Italiener. → komme, bin

### Auswahl: Choose
1. ___ Mädchen → der / die / **das**

### Zuordnen: Match
1. das Brot = bread

### Lesen: Read
> Lena trinkt Tee.
> Kaffee mag sie nicht.

1. Lena trinkt Kaffee. → falsch
2. Was trinkt Lena? → **Tee** / Kaffee
3. Was mag Lena nicht? → Kaffee | den Kaffee
";

#[test]
fn parses_sample() {
    let lesson = parse_lesson("u/l".into(), SAMPLE).unwrap();
    assert_eq!(lesson.title, "Test");
    assert_eq!(lesson.body, "# Intro\n\nSome **markdown**.");
    assert_eq!(lesson.exercises.len(), 4);
    assert_eq!(lesson.item_count(), 7);

    let Item::Typed { prompt, hint, accepted } = &lesson.exercises[0].items[0] else { panic!() };
    assert_eq!(
        (prompt.as_str(), hint.as_deref(), accepted.as_slice()),
        ("Du ___ Deutsch.", Some("sprechen"), &["sprichst".to_string()][..])
    );

    let Item::Choice { options, correct, .. } = &lesson.exercises[1].items[0] else { panic!() };
    assert_eq!((options[*correct].as_str(), options.len()), ("das", 3));

    let lesen = &lesson.exercises[3];
    assert_eq!(lesen.text.as_deref(), Some("Lena trinkt Tee.\nKaffee mag sie nicht."));
    assert!(matches!(lesen.items[0], Item::TrueFalse { answer: false, .. }));
    assert!(matches!(lesen.items[1], Item::Choice { correct: 0, .. }));
    assert!(matches!(&lesen.items[2], Item::Typed { accepted, .. } if accepted.len() == 2));
}

#[test]
fn rejects_bad_items() {
    let bad = SAMPLE.replace("**das**", "das");
    assert!(parse_lesson("u/l".into(), &bad).unwrap_err().contains("bold"));
    let bad = SAMPLE.replace("### Zuordnen", "### Matching");
    assert!(parse_lesson("u/l".into(), &bad).unwrap_err().contains("unknown exercise type"));
}

#[test]
fn next_lesson_crosses_into_the_next_unit_with_lessons() {
    let lesson = parse_lesson("u/l".into(), SAMPLE).unwrap();
    let unit =
        |lessons: usize| Unit { id: String::new(), title: String::new(), lessons: vec![lesson.clone(); lessons] };
    let units = [unit(2), unit(0), unit(1)];
    assert_eq!(next_lesson(&units, 0, 0), Some((0, 1)));
    assert_eq!(next_lesson(&units, 0, 1), Some((2, 0)), "skips the empty unit");
    assert_eq!(next_lesson(&units, 2, 0), None);
}

#[test]
fn all_lessons_parse() {
    let units = load().unwrap();
    for unit in &units {
        for lesson in &unit.lessons {
            assert!(!lesson.exercises.is_empty(), "{} has no exercises", lesson.id);
        }
    }
}

#[test]
fn reading_markdown_keeps_dialogue_turns_and_wraps_prose() {
    use super::reading_markdown;
    // A turn starts its own line; a wrapped line carries on the paragraph.
    assert_eq!(
        reading_markdown("**Tom:** Hallo!  \n**Lena:** Hi, Tom. Wie\ngeht's?"),
        "**Tom:** Hallo!  \n**Lena:** Hi, Tom. Wie\ngeht's?"
    );
    assert_eq!(
        reading_markdown("Ich heiße Clara. Meine\nMutter heißt Maria."),
        "Ich heiße Clara. Meine\nMutter heißt Maria."
    );
    // A bold heading without a colon isn't a turn, nor is a turn after a blank line.
    assert_eq!(
        reading_markdown("**Einkaufsliste**\n\n**Lena:** Bad\n- Milch"),
        "**Einkaufsliste**\n\n**Lena:** Bad\n- Milch"
    );
    assert_eq!(reading_markdown("Hallo Anna,\n**Jonas:** da"), "Hallo Anna,  \n**Jonas:** da");
}
