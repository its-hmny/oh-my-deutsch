//! The lesson review drill's items: every exercise item of every lesson, each
//! with a stable key for the progress database. See `docs/design/lesson-review.md`.
//!
//! An item is one numbered line of a lesson's exercises, except that a whole
//! `Zuordnen` group is one item, since matching needs the other pairs. Its key
//! is the lesson id and the item's text, so an edited item becomes a new one.

use super::Level;
use super::lessons::{ExerciseGroup, ExerciseKind, Item, Lesson, Unit};

/// Separates the lesson id from the item's text in a key.
pub const KEY_SEPARATOR: char = '#';

/// One review item, pointing into the lessons.
#[derive(Clone, Debug)]
pub struct ReviewItem {
    /// The item's key in the progress database: `"<lesson id>#<item text>"`.
    pub key: String,
    /// The unit's position in the course.
    pub unit: usize,
    /// The lesson's position in its unit.
    pub lesson: usize,
    /// The exercise group's position in the lesson.
    pub group: usize,
    /// The item's position in the group; `None` for a whole `Zuordnen` group.
    pub item: Option<usize>,
}

impl ReviewItem {
    pub fn unit<'a>(&self, units: &'a [Unit]) -> &'a Unit {
        &units[self.unit]
    }

    pub fn lesson<'a>(&self, units: &'a [Unit]) -> &'a Lesson {
        &units[self.unit].lessons[self.lesson]
    }

    pub fn group<'a>(&self, units: &'a [Unit]) -> &'a ExerciseGroup {
        &self.lesson(units).exercises[self.group]
    }

    /// The items the learner answers: one, or every pair of a `Zuordnen` group.
    pub fn items<'a>(&self, units: &'a [Unit]) -> &'a [Item] {
        let items = &self.group(units).items;
        match self.item {
            Some(ix) => std::slice::from_ref(&items[ix]),
            None => items,
        }
    }

    pub fn kind(&self, units: &[Unit]) -> ExerciseKind {
        self.group(units).kind
    }

    pub fn level(&self, units: &[Unit]) -> Level {
        self.lesson(units).level
    }
}

/// Every review item of `units`, in course order.
pub fn items(units: &[Unit]) -> Vec<ReviewItem> {
    let mut items = Vec::new();
    for (unit_ix, unit) in units.iter().enumerate() {
        for (lesson_ix, lesson) in unit.lessons.iter().enumerate() {
            for (group_ix, group) in lesson.exercises.iter().enumerate() {
                let item = |item: Option<usize>, text: String| ReviewItem {
                    key: format!("{}{KEY_SEPARATOR}{text}", lesson.id),
                    unit: unit_ix,
                    lesson: lesson_ix,
                    group: group_ix,
                    item,
                };
                if group.kind == ExerciseKind::Zuordnen {
                    items.push(item(None, pairs_text(&group.items)));
                    continue;
                }
                for (ix, entry) in group.items.iter().enumerate() {
                    let text = match group.kind {
                        ExerciseKind::Konjugiere => format!("{}: {}", group.instructions, item_text(entry)),
                        _ => item_text(entry),
                    };
                    items.push(item(Some(ix), text));
                }
            }
        }
    }
    items
}

/// An item's text for its key, rebuilt from the parsed item as its lesson line
/// writes it, without a typed item's `(hint)`: `"Du ___ Deutsch. → sprichst"`,
/// `"___ Apfel → **der** / die / das"`. The phone keeps hints only as parsed
/// Markdown, so leaving them out lets both apps build the same key.
pub fn item_text(item: &Item) -> String {
    match item {
        Item::Typed { prompt, accepted, .. } => format!("{prompt} → {}", accepted.join(" | ")),
        Item::Choice { prompt, options, correct } => {
            let options: Vec<String> = options
                .iter()
                .enumerate()
                .map(|(ix, option)| if ix == *correct { format!("**{option}**") } else { option.clone() })
                .collect();
            format!("{prompt} → {}", options.join(" / "))
        }
        Item::TrueFalse { prompt, answer } => format!("{prompt} → {}", if *answer { "richtig" } else { "falsch" }),
        Item::Pair { left, right } => format!("{left} = {right}"),
    }
}

/// A `Zuordnen` group's pairs in one line: `"das Brot = bread · die Milch = milk"`.
fn pairs_text(items: &[Item]) -> String {
    items.iter().map(item_text).collect::<Vec<_>>().join(" · ")
}

/// The prompt of a review item without its answer, for lists such as the
/// session summary and Progress: `"Du ___ Deutsch. (sprechen)"`, `"sein (Präsens): du"`.
pub fn prompt_text(item: &ReviewItem, units: &[Unit]) -> String {
    let group = item.group(units);
    match item.item.map(|ix| &group.items[ix]) {
        None => group.instructions.clone(),
        Some(entry) => {
            let prompt = match entry {
                Item::Typed { prompt, hint: Some(hint), .. } => format!("{prompt} ({hint})"),
                Item::Typed { prompt, .. } | Item::Choice { prompt, .. } | Item::TrueFalse { prompt, .. } => {
                    prompt.clone()
                }
                Item::Pair { left, .. } => left.clone(),
            };
            match group.kind {
                ExerciseKind::Konjugiere => format!("{}: {prompt}", group.instructions),
                _ => prompt,
            }
        }
    }
}

/// The right answer of a review item, for lists: `"sprichst"`, `"der"`, `"richtig"`,
/// or a `Zuordnen` group's pairs.
pub fn answer_text(item: &ReviewItem, units: &[Unit]) -> String {
    let group = item.group(units);
    match item.item.map(|ix| &group.items[ix]) {
        None => pairs_text(&group.items),
        Some(Item::Typed { accepted, .. }) => accepted.join(" / "),
        Some(Item::Choice { options, correct, .. }) => options[*correct].clone(),
        Some(Item::TrueFalse { answer, .. }) => if *answer { "richtig" } else { "falsch" }.to_string(),
        Some(Item::Pair { right, .. }) => right.clone(),
    }
}

/// The lesson id of a review key: everything before the first `#`.
pub fn lesson_of_key(key: &str) -> &str {
    key.split_once(KEY_SEPARATOR).map_or(key, |(lesson, _)| lesson)
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
