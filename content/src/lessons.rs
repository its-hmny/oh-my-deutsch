//! Markdown lessons from `content/lessons/`; the format is specified in
//! `content/lessons/README.md`.
//!
//! Each lesson is TOML front matter, a free-form markdown body, and an
//! `## Übungen` section of exercise groups that the app can check.

use include_dir::{Dir, include_dir};
use serde::Deserialize;

use super::Level;

static LESSONS_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/lessons");

const EXERCISES_HEADING: &str = "## Übungen";

/// A themed group of lessons, e.g. `01 · Erste Schritte`.
#[derive(Clone, Debug)]
pub struct Unit {
    /// Directory name, e.g. `"01-erste-schritte"`.
    pub id: String,
    /// Title from `CURRICULUM.md`, e.g. `"Erste Schritte (first steps)"`.
    pub title: String,
    pub lessons: Vec<Lesson>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LessonKind {
    Grammar,
    Vocabulary,
    Conversation,
}

impl LessonKind {
    pub fn label(self) -> &'static str {
        match self {
            LessonKind::Grammar => "Grammar",
            LessonKind::Vocabulary => "Vocabulary",
            LessonKind::Conversation => "Conversation",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Lesson {
    /// `"<unit dir>/<file stem>"`, e.g. `"01-erste-schritte/03-pronomen-und-sein"`.
    /// Persisted as the lesson's progress key, so don't rename files lightly.
    pub id: String,
    pub title: String,
    pub level: Level,
    pub kind: LessonKind,
    /// The vocabulary topic of its Wortschatz words, one of [`super::TOPICS`]' ids.
    pub topic: Option<String>,
    pub summary: String,
    /// Markdown shown to the learner (everything before `## Übungen`).
    pub body: String,
    pub exercises: Vec<ExerciseGroup>,
}

impl Lesson {
    pub fn item_count(&self) -> usize {
        self.exercises.iter().map(|group| group.items.len()).sum()
    }
}

/// The exercise types of the `### <Type>: <instructions>` headings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExerciseKind {
    /// Fill in the gap(s). Items are [`Item::Typed`].
    Luecke,
    /// Multiple choice. Items are [`Item::Choice`].
    Auswahl,
    /// Translate into German. Items are [`Item::Typed`].
    Uebersetze,
    /// Put the words in order. Items are [`Item::Typed`].
    Ordne,
    /// Rewrite following the `(instruction)` hint. Items are [`Item::Typed`].
    Umformen,
    /// Conjugation table; the prompt is the person. Items are [`Item::Typed`].
    Konjugiere,
    /// Match pairs. Items are [`Item::Pair`].
    Zuordnen,
    /// Reading comprehension on [`ExerciseGroup::text`]. Items are
    /// [`Item::TrueFalse`], [`Item::Choice`] or [`Item::Typed`].
    Lesen,
}

impl ExerciseKind {
    /// Every type, in the order of the lesson format's table.
    pub const ALL: [ExerciseKind; 8] = [
        Self::Luecke,
        Self::Auswahl,
        Self::Uebersetze,
        Self::Ordne,
        Self::Umformen,
        Self::Konjugiere,
        Self::Zuordnen,
        Self::Lesen,
    ];

    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "Lücke" => Self::Luecke,
            "Auswahl" => Self::Auswahl,
            "Übersetze" => Self::Uebersetze,
            "Ordne" => Self::Ordne,
            "Umformen" => Self::Umformen,
            "Konjugiere" => Self::Konjugiere,
            "Zuordnen" => Self::Zuordnen,
            "Lesen" => Self::Lesen,
            _ => return None,
        })
    }

    /// A stable ASCII id, as the mobile app names the type, e.g. `"luecke"`. Saved in drill setups.
    pub fn id(self) -> &'static str {
        match self {
            Self::Luecke => "luecke",
            Self::Auswahl => "auswahl",
            Self::Uebersetze => "uebersetze",
            Self::Ordne => "ordne",
            Self::Umformen => "umformen",
            Self::Konjugiere => "konjugiere",
            Self::Zuordnen => "zuordnen",
            Self::Lesen => "lesen",
        }
    }

    /// The type whose [`Self::name`] is `name`, e.g. `"Lücke"`, as `lesson_run_groups` stores it.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::parse(name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Luecke => "Lücke",
            Self::Auswahl => "Auswahl",
            Self::Uebersetze => "Übersetze",
            Self::Ordne => "Ordne",
            Self::Umformen => "Umformen",
            Self::Konjugiere => "Konjugiere",
            Self::Zuordnen => "Zuordnen",
            Self::Lesen => "Lesen",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExerciseGroup {
    pub kind: ExerciseKind,
    /// Heading text after the colon, e.g. `"Fill in the verb"` or `"sein (Präsens)"`.
    pub instructions: String,
    /// Blockquote text before the items (the reading text for `Lesen`).
    pub text: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub enum Item {
    /// A typed answer. `prompt` has any trailing `(hint)` removed.
    Typed {
        prompt: String,
        hint: Option<String>,
        accepted: Vec<String>,
    },
    Choice {
        prompt: String,
        options: Vec<String>,
        correct: usize,
    },
    TrueFalse {
        prompt: String,
        answer: bool,
    },
    Pair {
        left: String,
        right: String,
    },
}

/// A `Lesen` text as Markdown to draw. A dialogue keeps one turn per line: a line
/// that starts a speaker's turn (`**Name:** …`) gets a hard break before it. Any
/// other line wraps on like a Markdown paragraph, so hard-wrapped prose reads as
/// one paragraph; blank lines, lists and headings are Markdown's.
pub fn reading_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous: Option<&str> = None;
    for line in text.lines().map(str::trim_end) {
        if let Some(previous) = previous {
            out.push_str(if !previous.is_empty() && starts_turn(line) { "  \n" } else { "\n" });
        }
        out.push_str(line);
        previous = Some(line);
    }
    out
}

/// Whether `line` starts a dialogue turn: `**Name:**` at its start.
fn starts_turn(line: &str) -> bool {
    line.strip_prefix("**")
        .and_then(|rest| rest.find("**").map(|end| &rest[..end]))
        .is_some_and(|name| name.ends_with(':'))
}

/// The lesson after lesson `index` of unit `unit`, as `(unit, index)`,
/// crossing into the next unit that has lessons.
pub fn next_lesson(units: &[Unit], unit: usize, index: usize) -> Option<(usize, usize)> {
    if index + 1 < units[unit].lessons.len() {
        return Some((unit, index + 1));
    }
    (unit + 1..units.len()).find(|&next| !units[next].lessons.is_empty()).map(|next| (next, 0))
}

/// Loads every lesson, grouped into units in directory order.
pub fn load() -> Result<Vec<Unit>, String> {
    let unit_titles = LESSONS_DIR
        .get_file("CURRICULUM.md")
        .and_then(|file| file.contents_utf8())
        .map(parse_unit_titles)
        .unwrap_or_default();

    let mut units = Vec::new();
    for dir in LESSONS_DIR.dirs() {
        let id = dir.path().to_string_lossy().into_owned();
        let number = id.split('-').next().unwrap_or_default().to_string();
        let title =
            unit_titles.iter().find(|(n, _)| *n == number).map_or_else(|| id.clone(), |(_, title)| title.clone());

        let mut lessons = Vec::new();
        for file in dir.files().filter(|f| f.path().extension().is_some_and(|ext| ext == "md")) {
            let path = file.path();
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let source = file.contents_utf8().ok_or_else(|| format!("{}: not UTF-8", path.display()))?;
            let lesson = parse_lesson(format!("{id}/{stem}"), source)
                .map_err(|err| format!("content/lessons/{}: {err}", path.display()))?;
            lessons.push(lesson);
        }
        lessons.sort_by(|a, b| a.id.cmp(&b.id));
        units.push(Unit { id, title, lessons });
    }
    units.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(units)
}

/// Extracts `("01", "Erste Schritte (first steps)")` from `### 01 · Erste Schritte (first steps)`.
fn parse_unit_titles(curriculum: &str) -> Vec<(String, String)> {
    curriculum
        .lines()
        .filter_map(|line| line.strip_prefix("### "))
        .filter_map(|rest| rest.split_once(" · "))
        .map(|(number, title)| (number.trim().to_string(), title.trim().to_string()))
        .collect()
}

#[derive(Deserialize)]
struct FrontMatter {
    title: String,
    level: Level,
    kind: LessonKind,
    topic: Option<String>,
    summary: String,
}

pub(crate) fn parse_lesson(id: String, source: &str) -> Result<Lesson, String> {
    let source = source.replace("\r\n", "\n");
    let rest = source.strip_prefix("+++\n").ok_or("missing `+++` front matter")?;
    let (front, rest) = rest.split_once("\n+++\n").ok_or("unterminated `+++` front matter")?;
    let meta: FrontMatter = toml::from_str(front).map_err(|err| format!("front matter: {err}"))?;

    let (body, exercises) = match rest.find(&format!("\n{EXERCISES_HEADING}")) {
        Some(pos) => (&rest[..pos], &rest[pos + 1 + EXERCISES_HEADING.len()..]),
        None => (rest, ""),
    };

    Ok(Lesson {
        id,
        title: meta.title,
        level: meta.level,
        kind: meta.kind,
        topic: meta.topic,
        summary: meta.summary,
        body: body.trim().to_string(),
        exercises: parse_exercises(exercises)?,
    })
}

fn parse_exercises(source: &str) -> Result<Vec<ExerciseGroup>, String> {
    let mut groups: Vec<ExerciseGroup> = Vec::new();

    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        let context = |err: String| format!("exercises line {}: {err}", index + 1);

        if let Some(heading) = line.strip_prefix("### ") {
            let (kind, instructions) = heading.split_once(':').unwrap_or((heading, ""));
            let kind = ExerciseKind::parse(kind.trim())
                .ok_or_else(|| context(format!("unknown exercise type `{}`", kind.trim())))?;
            groups.push(ExerciseGroup {
                kind,
                instructions: instructions.trim().to_string(),
                text: None,
                items: Vec::new(),
            });
            continue;
        }

        if line.is_empty() {
            continue;
        }
        let group = groups.last_mut().ok_or_else(|| context("content before the first `###` group".into()))?;

        if let Some(quote) = line.strip_prefix('>') {
            let text = group.text.get_or_insert_with(String::new);
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(quote.trim());
        } else if let Some(item) = strip_list_number(line) {
            group.items.push(parse_item(group.kind, item).map_err(context)?);
        } else {
            return Err(context(format!("expected `1. prompt → answer`, got `{line}`")));
        }
    }

    if let Some(empty) = groups.iter().find(|group| group.items.is_empty()) {
        return Err(format!("exercise group `{}: {}` has no items", empty.kind.name(), empty.instructions));
    }
    Ok(groups)
}

/// `"12. foo"` → `Some("foo")`.
fn strip_list_number(line: &str) -> Option<&str> {
    let (number, rest) = line.split_once(". ")?;
    number.chars().all(|c| c.is_ascii_digit()).then_some(rest.trim())
}

fn parse_item(kind: ExerciseKind, item: &str) -> Result<Item, String> {
    if kind == ExerciseKind::Zuordnen {
        let (left, right) = item.split_once(" = ").ok_or("expected `left = right`")?;
        return Ok(Item::Pair { left: left.trim().to_string(), right: right.trim().to_string() });
    }

    let (prompt, answer) =
        item.rsplit_once('→').or_else(|| item.rsplit_once("->")).ok_or("expected `prompt → answer`")?;
    let (prompt, answer) = (prompt.trim().to_string(), answer.trim());

    if answer.contains("**") {
        let options: Vec<&str> = answer.split(" / ").map(str::trim).collect();
        let correct = options
            .iter()
            .position(|option| option.starts_with("**") && option.ends_with("**"))
            .ok_or("no **bold** correct option")?;
        let options = options.iter().map(|option| option.trim_matches('*').trim().to_string()).collect();
        return Ok(Item::Choice { prompt, options, correct });
    }
    if kind == ExerciseKind::Auswahl {
        return Err("`Auswahl` items need a **bold** correct option".into());
    }

    if kind == ExerciseKind::Lesen && matches!(answer, "richtig" | "falsch") {
        return Ok(Item::TrueFalse { prompt, answer: answer == "richtig" });
    }

    let (prompt, hint) = split_hint(&prompt);
    let accepted: Vec<String> = answer.split(" | ").map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
    if accepted.is_empty() {
        return Err("empty answer".into());
    }
    Ok(Item::Typed { prompt, hint, accepted })
}

/// `"Du ___ Deutsch. (sprechen)"` → `("Du ___ Deutsch.", Some("sprechen"))`.
fn split_hint(prompt: &str) -> (String, Option<String>) {
    if let Some(inner) = prompt.strip_suffix(')')
        && let Some(open) = inner.rfind('(')
    {
        let hint = inner[open + 1..].trim();
        if !hint.is_empty() {
            return (inner[..open].trim().to_string(), Some(hint.to_string()));
        }
    }
    (prompt.to_string(), None)
}

#[cfg(test)]
#[path = "lessons_tests.rs"]
mod tests;
