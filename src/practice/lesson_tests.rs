use super::*;

fn group(kind: ExerciseKind, items: Vec<Item>) -> ExerciseGroup {
    ExerciseGroup { kind, instructions: String::new(), text: None, items }
}

fn typed(prompt: &str, accepted: &[&str]) -> Item {
    Item::Typed { prompt: prompt.into(), hint: None, accepted: accepted.iter().map(|a| a.to_string()).collect() }
}

fn pair(left: &str, right: &str) -> Item {
    Item::Pair { left: left.into(), right: right.into() }
}

fn run(groups: &[ExerciseGroup]) -> Run<'_> {
    Run::new(true, groups.iter().map(|group| (group, group.items.iter().collect())).collect())
}

/// The prompts (or left sides) of a run's items, group by group.
fn prompts(run: &Run) -> Vec<Vec<String>> {
    let prompt = |item: &Item| match item {
        Item::Typed { prompt, .. } | Item::Choice { prompt, .. } | Item::TrueFalse { prompt, .. } => prompt.clone(),
        Item::Pair { left, .. } => left.clone(),
    };
    run.groups.iter().map(|group| group.items.iter().map(|item| prompt(item.item)).collect()).collect()
}

#[test]
fn only_translations_tolerate_typos() {
    let accepted = ["Ich möchte einen Kaffee.".to_string()];
    assert_eq!(
        check_typed(ExerciseKind::Uebersetze, "Ich möchte einen Kafee", &accepted),
        Verdict::Close { expected: "Ich möchte einen Kaffee.".into() }
    );
    for kind in [ExerciseKind::Luecke, ExerciseKind::Ordne, ExerciseKind::Umformen, ExerciseKind::Konjugiere] {
        assert_eq!(check_typed(kind, "Ich möchte einen Kafee", &accepted), Verdict::Wrong, "{kind:?}");
        assert_eq!(check_typed(kind, "ich moechte einen kaffee", &accepted), Verdict::Correct, "{kind:?}");
    }
}

#[test]
fn counts_gaps() {
    assert_eq!(gap_count(&typed("Ich ___ aus Rom und ___ Italiener.", &[])), 2);
    assert_eq!(gap_count(&typed("Du ___ Deutsch.", &[])), 1);
    assert_eq!(gap_count(&typed("Translate: I am here.", &[])), 0);
    assert_eq!(gap_count(&pair("das Brot", "bread")), 0);
}

#[test]
fn typed_answers_get_one_attempt() {
    let groups = [group(ExerciseKind::Luecke, vec![typed("Du ___ Deutsch.", &["sprichst"])])];
    let mut run = run(&groups);

    assert!(!run.check_typed(0, 0, "   "), "a blank answer isn't checked");
    assert_eq!(run.groups[0].items[0].answer, Answer::Open);

    assert!(run.check_typed(0, 0, "sprechst"));
    assert!(!run.groups[0].items[0].is_correct());
    assert!(!run.check_typed(0, 0, "sprichst"), "a checked answer can't be retried");
    assert!(!run.groups[0].items[0].is_correct());

    run.override_correct(0, 0);
    assert!(run.groups[0].items[0].is_correct());
    assert_eq!(run.correct(), 1);
}

#[test]
fn close_answers_count_as_correct() {
    let groups =
        [group(ExerciseKind::Uebersetze, vec![typed("I would like a coffee.", &["Ich möchte einen Kaffee."])])];
    let mut run = run(&groups);
    run.check_typed(0, 0, "Ich möchte einen Kafee");
    assert!(matches!(run.groups[0].items[0].answer, Answer::Typed { verdict: Verdict::Close { .. }, .. }));
    assert!(run.groups[0].items[0].is_correct());
}

#[test]
fn picks() {
    let groups = [group(
        ExerciseKind::Lesen,
        vec![
            Item::Choice {
                prompt: "Was trinkt Lena?".into(),
                options: vec!["Tee".into(), "Kaffee".into()],
                correct: 0,
            },
            Item::TrueFalse { prompt: "Lena trinkt Kaffee.".into(), answer: false },
            Item::TrueFalse { prompt: "Lena trinkt Tee.".into(), answer: true },
        ],
    )];
    let mut run = run(&groups);

    run.pick(0, 0, 1);
    run.pick(0, 0, 0);
    assert_eq!(run.groups[0].items[0].answer, Answer::Picked { option: 1 }, "the first pick counts");
    assert!(!run.groups[0].items[0].is_correct());

    // `0` is "richtig", `1` is "falsch".
    run.pick(0, 1, 1);
    run.pick(0, 2, 0);
    assert!(run.groups[0].items[1].is_correct());
    assert!(run.groups[0].items[2].is_correct());
    assert!(run.groups[0].is_complete());
    assert_eq!((run.correct(), run.total()), (2, 3));
}

#[test]
fn matching() {
    let groups = [group(ExerciseKind::Zuordnen, vec![pair("das Brot", "bread"), pair("der Tee", "tea")])];
    let mut run = run(&groups);
    let matching = |run: &Run| {
        let matching = run.groups[0].matching.as_ref().unwrap();
        (matching.selected, matching.wrong)
    };

    run.select_right(0, 1);
    assert_eq!(matching(&run), (None, None), "a right side does nothing without a left one");

    run.select_left(0, 0);
    run.select_left(0, 0);
    assert_eq!(matching(&run), (None, None), "clicking the selected left side again deselects it");

    run.select_left(0, 0);
    run.select_right(0, 1);
    assert_eq!(matching(&run), (None, Some((0, 1))));
    assert_eq!(run.groups[0].items[0].answer, Answer::Open);

    run.select_left(0, 0);
    assert_eq!(matching(&run), (Some(0), None), "the next click clears the wrong guess");
    run.select_right(0, 0);
    assert_eq!(run.groups[0].items[0].answer, Answer::Matched { missed: true });
    assert!(!run.groups[0].items[0].is_correct(), "a pair matched after a wrong guess counts as missed");

    run.select_left(0, 1);
    run.select_right(0, 1);
    assert_eq!(run.groups[0].items[1].answer, Answer::Matched { missed: false });
    assert!(run.groups[0].is_complete());
    assert_eq!(run.correct(), 1);
}

#[test]
fn pairs_with_the_same_right_side_are_interchangeable() {
    let groups = [group(ExerciseKind::Zuordnen, vec![pair("der Junge", "boy"), pair("der Knabe", "boy")])];
    let mut run = run(&groups);
    run.groups[0].matching.as_mut().unwrap().right_order = vec![0, 1];

    // "der Junge" matched with the second "boy": correct, and the two swap places
    // so the button that was clicked is the one that shows as matched.
    run.select_left(0, 0);
    run.select_right(0, 1);
    assert_eq!(run.groups[0].items[0].answer, Answer::Matched { missed: false });
    assert_eq!(run.groups[0].matching.as_ref().unwrap().right_order, [1, 0]);
}

#[test]
fn practice_round_of_missed_items() {
    let groups = [
        group(ExerciseKind::Luecke, vec![typed("eins", &["eins"]), typed("zwei", &["zwei"])]),
        group(ExerciseKind::Zuordnen, vec![pair("das Brot", "bread"), pair("der Tee", "tea")]),
        group(ExerciseKind::Konjugiere, vec![typed("ich", &["bin"])]),
    ];
    let mut run = run(&groups);
    run.check_typed(0, 0, "eins");
    run.check_typed(0, 1, "drei");
    run.select_left(1, 0);
    run.select_right(1, 1);
    run.select_left(1, 0);
    run.select_right(1, 0);
    run.select_left(1, 1);
    run.select_right(1, 1);
    run.check_typed(2, 0, "bin");

    let missed = run.missed();
    assert!(!missed.scored);
    // Only the wrong typed item comes back; the matching board comes back whole;
    // a group without misses is left out.
    assert_eq!(prompts(&missed), [vec!["zwei"], vec!["das Brot", "der Tee"]]);
    assert!(missed.groups.iter().flat_map(|group| &group.items).all(|item| item.answer == Answer::Open));
    assert!(missed.groups[1].matching.is_some());

    let mut missed = missed;
    missed.check_typed(0, 0, "zwei");
    missed.current = 1;
    assert!(missed.is_last_group());
    for i in 0..2 {
        missed.select_left(1, i);
        missed.select_right(1, i);
    }
    assert!(missed.missed().groups.is_empty());
}

#[test]
fn full_run_covers_every_item() {
    let units = crate::content::lessons::load().unwrap();
    let lesson = units.iter().flat_map(|unit| &unit.lessons).next().unwrap();
    let run = Run::full(lesson);
    assert!(run.scored);
    assert_eq!(run.total(), lesson.item_count());
    assert_eq!(run.correct(), 0);
    for group in &run.groups {
        assert_eq!(group.matching.is_some(), group.group.kind == ExerciseKind::Zuordnen);
    }
}
