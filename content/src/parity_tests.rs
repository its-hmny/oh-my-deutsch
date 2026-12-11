//! The cases the mobile app's content parser (`mobile/lib/course/`, `mobile/lib/drills/`) runs
//! too; see `helpers/parity/README.md`. `lessons/` holds lessons with what each must parse
//! into, as the mobile app sees it, and `content.json` the counts of the whole of `content/`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::lessons::{self, ExerciseKind, Item, Lesson};
use super::markdown;

fn parity_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../helpers/parity")
}

fn read_json(path: &Path) -> Value {
    let source = std::fs::read_to_string(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    serde_json::from_str(&source).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// The exercise type's id in the mobile app.
fn kind_id(kind: ExerciseKind) -> &'static str {
    match kind {
        ExerciseKind::Luecke => "luecke",
        ExerciseKind::Auswahl => "auswahl",
        ExerciseKind::Uebersetze => "uebersetze",
        ExerciseKind::Ordne => "ordne",
        ExerciseKind::Umformen => "umformen",
        ExerciseKind::Konjugiere => "konjugiere",
        ExerciseKind::Zuordnen => "zuordnen",
        ExerciseKind::Lesen => "lesen",
    }
}

/// `lesson` as the mobile app has it: its body and `Lesen` texts as blocks, its hints as
/// inlines. Fails on Markdown the app can't draw.
pub fn app_lesson(lesson: &Lesson) -> Result<Value, String> {
    let Lesson { id: _, title, level, kind, topic, summary, body, exercises } = lesson;
    let mut groups = Vec::new();
    for (ix, group) in exercises.iter().enumerate() {
        let lessons::ExerciseGroup { kind, instructions, text, items } = group;
        let context = |err: String| format!("exercise group {}: {err}", ix + 1);
        // Each line of the text is its own line, as on the desktop (`hard_breaks` in
        // desktop/src/ui/lessons/lesson.rs).
        let text = text
            .as_deref()
            .map(|text| markdown::blocks(&text.lines().map(str::trim_end).collect::<Vec<_>>().join("  \n")))
            .transpose()
            .map_err(context)?;
        let items = items
            .iter()
            .map(|item| {
                Ok(match item {
                    Item::Typed { prompt, hint, accepted } => {
                        let hint = hint.as_deref().map(markdown::hint).transpose()?;
                        json!({ "type": "typed", "prompt": prompt, "hint": hint, "accepted": accepted })
                    }
                    Item::Choice { prompt, options, correct } => {
                        json!({ "type": "choice", "prompt": prompt, "options": options, "correct": correct })
                    }
                    Item::TrueFalse { prompt, answer } => {
                        json!({ "type": "trueFalse", "prompt": prompt, "answer": answer })
                    }
                    Item::Pair { left, right } => json!({ "type": "pair", "left": left, "right": right }),
                })
            })
            .collect::<Result<Vec<_>, String>>()
            .map_err(context)?;
        groups.push(json!({ "kind": kind_id(*kind), "instructions": instructions, "text": text, "items": items }));
    }
    Ok(json!({
        "title": title,
        "level": level.as_str(),
        "kind": kind.label().to_lowercase(),
        "topic": topic,
        "summary": summary,
        "body": markdown::blocks(body)?,
        "exercises": groups,
    }))
}

/// Each `lessons/<name>.md` parses into its `<name>.json`'s `lesson`, or fails with an error
/// containing its `error`.
#[test]
fn lesson_cases() {
    let dir = parity_dir().join("lessons");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("{}: {err}", dir.display()))
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(".md").map(String::from))
        .collect();
    names.sort();
    assert!(names.len() >= 10, "{} cases", names.len());

    for name in &names {
        let source = std::fs::read_to_string(dir.join(format!("{name}.md"))).unwrap();
        let case = read_json(&dir.join(format!("{name}.json")));
        let parsed = lessons::parse_lesson(format!("parity/{name}"), &source).and_then(|lesson| app_lesson(&lesson));
        match (case.get("error").and_then(Value::as_str), parsed) {
            (Some(expected), Err(err)) => assert!(err.contains(expected), "{name}: expected `{expected}`, got `{err}`"),
            (Some(expected), Ok(_)) => panic!("{name}: parsed, but expected the error `{expected}`"),
            (None, Ok(lesson)) => assert!(
                lesson == case["lesson"],
                "{name}: parsed into\n{}\nbut the case expects\n{}",
                serde_json::to_string_pretty(&lesson).unwrap(),
                serde_json::to_string_pretty(&case["lesson"]).unwrap()
            ),
            (None, Err(err)) => panic!("{name}: {err}"),
        }
    }
}

/// The whole of `content/` has what `content.json` counts, as the mobile app's parser finds too.
#[test]
fn content_counts() {
    let content = super::get();
    let counts = read_json(&parity_dir().join("content.json"));
    let lessons: Vec<&Lesson> = content.units.iter().flat_map(|unit| &unit.lessons).collect();
    let actual = json!({
        "units": content.units.len(),
        "lessons": lessons.len(),
        "items": lessons.iter().map(|lesson| lesson.item_count()).sum::<usize>(),
        "nouns": content.nouns.len(),
        "prefixVerbs": content.prefix_verbs.len(),
        "irregularVerbs": content.irregular_verbs.len(),
        "vocabulary": content.vocabulary.len(),
        "topics": super::TOPICS.iter().map(|(id, label, description)| [id, label, description]).collect::<Vec<_>>(),
        "lessonItems": lessons.iter().map(|lesson| (lesson.id.clone(), json!(lesson.item_count()))).collect::<serde_json::Map<_, _>>(),
    });
    let mut problems = Vec::new();
    for (key, value) in actual.as_object().unwrap() {
        if counts.get(key) != Some(value) {
            problems.push(format!("{key}: {value}, but content.json has {}", counts.get(key).unwrap_or(&Value::Null)));
        }
    }
    assert!(problems.is_empty(), "update helpers/parity/content.json:\n{}", problems.join("\n"));
}

/// Every lesson uses only the Markdown the mobile app draws.
#[test]
fn lessons_use_markdown_the_phone_draws() {
    let problems: Vec<String> = super::get()
        .units
        .iter()
        .flat_map(|unit| &unit.lessons)
        .filter_map(|lesson| app_lesson(lesson).err().map(|err| format!("content/lessons/{}.md: {err}", lesson.id)))
        .collect();
    assert!(
        problems.is_empty(),
        "map it in content/src/markdown.rs and mobile/lib/content/markdown.ts, and draw it in the app, first:\n{}",
        problems.join("\n")
    );
}
