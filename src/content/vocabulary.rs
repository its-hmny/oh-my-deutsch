//! The vocabulary drills' words, read from the lessons' `## Wortschatz` tables.
//!
//! The table rules are in `content/lessons/README.md`, and the design in
//! `docs/design/vocabulary.md`. In short: the first column is the German word,
//! `Artikel`/`Plural` make it a noun table, `English` holds the meanings, and
//! any other column is shown in the details. A word listed in several lessons
//! is one [`Word`].

use std::collections::HashMap;

use super::lessons::{Lesson, Unit};
use super::{Article, Level, Noun};

const HEADING: &str = "## Wortschatz";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartOfSpeech {
    Noun,
    Verb,
    Other,
}

impl PartOfSpeech {
    pub const ALL: [PartOfSpeech; 3] = [PartOfSpeech::Noun, PartOfSpeech::Verb, PartOfSpeech::Other];

    /// Stable id, used by the drill setup.
    pub fn id(self) -> &'static str {
        match self {
            PartOfSpeech::Noun => "noun",
            PartOfSpeech::Verb => "verb",
            PartOfSpeech::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PartOfSpeech::Noun => "Nouns",
            PartOfSpeech::Verb => "Verbs",
            PartOfSpeech::Other => "Other",
        }
    }
}

/// A word of the vocabulary drills.
#[derive(Clone, Debug)]
pub struct Word {
    /// The German answer, e.g. `"Hund"` or `"tragen"`. The item key.
    pub key: String,
    /// Other accepted German answers, from `(oder …)` in the lesson.
    pub alternatives: Vec<String>,
    /// Nouns only, usually one; `der`, `die` for *Deutsche*. Plural-only nouns have `die`.
    pub articles: Vec<Article>,
    /// The plural, without article.
    pub plural: Option<String>,
    /// A plural-only noun, such as *Leute*: `key` is the plural.
    pub plural_only: bool,
    /// The English cells as the lessons write them, e.g. `"(woolly) hat, cap"`. The first is the
    /// English → German prompt.
    pub glosses: Vec<String>,
    /// Accepted English answers, main one first.
    pub meanings: Vec<String>,
    /// Forms or usage from the German cell's parenthesis, e.g. `"du trägst, er trägt"`.
    pub note: Option<String>,
    /// Other columns of the row, as `(header, value)`, e.g. `("Gegenteil", "klein")`.
    pub extra: Vec<(String, String)>,
    pub part: PartOfSpeech,
    /// The lowest level of the lessons that list it.
    pub level: Level,
    /// Ids of the lessons that list it, in course order.
    pub lessons: Vec<String>,
    /// Ids from [`super::TOPICS`].
    pub topics: Vec<&'static str>,
}

impl Word {
    /// Every accepted German answer, main one first.
    pub fn forms(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.key.as_str()).chain(self.alternatives.iter().map(String::as_str))
    }

    /// The word as a German prompt: `"der Hund"`, `"der/die Deutsche"`, `"tragen"`.
    pub fn german(&self) -> String {
        if self.articles.is_empty() {
            return self.key.clone();
        }
        let articles: Vec<&str> = self.articles.iter().map(|article| article.as_str()).collect();
        format!("{} {}", articles.join("/"), self.key)
    }
}

/// Reads every lesson's Wortschatz tables into words, merged across lessons.
///
/// `nouns` (the articles drill's) gives listed nouns their topic. The error
/// lists every row that breaks the table rules, one per line.
pub fn from_lessons(units: &[Unit], nouns: &[Noun]) -> Result<Vec<Word>, String> {
    let mut words: Vec<Word> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut errors = Vec::new();
    for lesson in units.iter().flat_map(|unit| &unit.lessons) {
        let mut report = |err: String| errors.push(format!("content/lessons/{}.md: {err}", lesson.id));
        for row in rows(lesson, &mut report) {
            match index.get(&row.key) {
                Some(&ix) => {
                    if let Err(err) = merge(&mut words[ix], row, lesson) {
                        errors.push(format!("content/lessons/{}.md: {err}", lesson.id));
                    }
                }
                None => {
                    index.insert(row.key.clone(), words.len());
                    words.push(row);
                }
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    for word in &mut words {
        if let Some(noun) = nouns.iter().find(|noun| !word.articles.is_empty() && noun.word == word.key)
            && let Some((id, ..)) = super::TOPICS.iter().find(|(id, ..)| *id == noun.topic)
        {
            word.topics = vec![id];
        }
    }
    Ok(words)
}

/// Adds a later lesson's row for the same word. Two articles (*der/die Deutsche*) are both kept.
/// Two noun rows must agree on the plural, `–` included.
fn merge(word: &mut Word, row: Word, lesson: &Lesson) -> Result<(), String> {
    if word.part == PartOfSpeech::Noun
        && row.part == PartOfSpeech::Noun
        && (&word.plural, word.plural_only) != (&row.plural, row.plural_only)
    {
        let show = |word: &Word| match (&word.plural, word.plural_only) {
            (_, true) => "(nur Plural)".to_string(),
            (Some(plural), false) => plural.clone(),
            (None, false) => "–".to_string(),
        };
        return Err(format!(
            "{} has the plural {}, but {} in {}",
            row.key,
            show(&row),
            show(word),
            word.lessons.join(", ")
        ));
    }
    for article in row.articles {
        if !word.articles.contains(&article) {
            word.articles.push(article);
        }
    }
    word.plural = word.plural.take().or(row.plural);
    word.plural_only |= row.plural_only;
    if row.part == PartOfSpeech::Noun {
        word.part = PartOfSpeech::Noun;
    }
    for meaning in row.meanings {
        if !word.meanings.contains(&meaning) {
            word.meanings.push(meaning);
        }
    }
    for alternative in row.alternatives {
        if !word.alternatives.contains(&alternative) {
            word.alternatives.push(alternative);
        }
    }
    for gloss in row.glosses {
        if !word.glosses.contains(&gloss) {
            word.glosses.push(gloss);
        }
    }
    word.note = word.note.take().or(row.note);
    word.level = word.level.min(lesson.level);
    if !word.lessons.contains(&lesson.id) {
        word.lessons.push(lesson.id.clone());
    }
    for topic in row.topics {
        if !word.topics.contains(&topic) {
            word.topics.push(topic);
        }
    }
    Ok(())
}

/// The drillable rows of `lesson`'s Wortschatz section; rows that break the rules go to `report`.
fn rows(lesson: &Lesson, report: &mut impl FnMut(String)) -> Vec<Word> {
    // The section runs from its heading to the next `## ` heading.
    let section = lesson
        .body
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != HEADING)
        .skip(1)
        .take_while(|line| !line.starts_with("## "));
    let topic = match &lesson.topic {
        Some(topic) => {
            let found = super::TOPICS.iter().find(|(id, ..)| id == topic);
            if found.is_none() {
                report(format!("unknown topic `{topic}`"));
            }
            found.map(|(id, ..)| *id)
        }
        None => None,
    };

    let mut words = Vec::new();
    let mut header: Option<Vec<String>> = None;
    for line in section {
        if !line.starts_with('|') {
            header = None;
            continue;
        }
        let cells = split_row(line);
        if cells.iter().all(|cell| cell.chars().all(|c| matches!(c, '-' | ':' | ' '))) {
            continue;
        }
        let Some(columns) = &header else {
            header = Some(cells);
            continue;
        };
        let row = Row { columns, cells: &cells };
        match row.words(lesson, topic) {
            Ok(row_words) => words.extend(row_words),
            Err(err) => report(format!("Wortschatz row `{line}`: {err}")),
        }
    }
    words
}

fn split_row(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(|cell| cell.trim().to_string()).collect()
}

struct Row<'a> {
    columns: &'a [String],
    cells: &'a [String],
}

impl Row<'_> {
    fn cell(&self, header: &str) -> Option<&str> {
        let ix = self.columns.iter().position(|column| column == header)?;
        self.cells.get(ix).map(String::as_str)
    }

    fn words(&self, lesson: &Lesson, topic: Option<&'static str>) -> Result<Vec<Word>, String> {
        if self.cells.len() != self.columns.len() {
            return Err(format!("{} cells for {} columns", self.cells.len(), self.columns.len()));
        }
        let german = strip_emphasis(&self.cells[0]);
        // A table without an `English` column, e.g. `Kurzform | Langform`, isn't a word list.
        let Some(english) = self.cell("English") else { return Ok(Vec::new()) };
        let english = strip_emphasis(english);
        // Gapped phrases, whole sentences and rows with no English meaning (`(softening words)`)
        // are for reading, not drilling.
        let gapped = german.contains('…') || german.contains("...") || german.ends_with(['?', '.', '!']);
        if gapped || parse_meanings(&english).is_empty() {
            return Ok(Vec::new());
        }

        let article = match self.cell("Artikel") {
            Some(article) => Some(match article {
                "der" => Article::Der,
                "die" => Article::Die,
                "das" => Article::Das,
                other => return Err(format!("unknown article `{other}`")),
            }),
            None => None,
        };
        let (plural, plural_only) = match self.cell("Plural") {
            Some("–" | "-" | "") | None => (None, false),
            Some("(nur Plural)") => (None, true),
            Some(plural) if plural.contains(['(', ')']) => {
                return Err(format!("plural `{plural}`: write a plural-only noun as `(nur Plural)`"));
            }
            Some(plural) => (Some(plural.to_string()), false),
        };
        let extra: Vec<(String, String)> = self
            .columns
            .iter()
            .zip(self.cells)
            .skip(1)
            .filter(|(column, value)| !matches!(column.as_str(), "Artikel" | "Plural" | "English") && !value.is_empty())
            .map(|(column, value)| (column.clone(), strip_emphasis(value)))
            .collect();

        // `hell / dunkel | bright / dark` is two words.
        let german_parts: Vec<&str> = german.split(" / ").collect();
        let english_parts: Vec<&str> = english.split(" / ").collect();
        let pairs: Vec<(&str, &str)> = if german_parts.len() == 1 {
            // `big – small` or `Mr / gentleman` reads as one meaning: two words need two rows or a pair.
            if english_parts.len() > 1 || english.contains(" – ") {
                return Err(format!(
                    "`{english}` looks like two meanings: separate meanings with `,` or write a pair, e.g. `hell / dunkel | bright / dark`"
                ));
            }
            vec![(german.as_str(), english.as_str())]
        } else if german_parts.len() == english_parts.len() && article.is_none() {
            german_parts.into_iter().zip(english_parts).collect()
        } else {
            return Err("a ` / ` pair needs as many English parts, e.g. `hell / dunkel | bright / dark`".into());
        };

        pairs
            .into_iter()
            .map(|(german, english)| {
                let (key, alternatives, note) = parse_german(german)?;
                let meanings = parse_meanings(english);
                if meanings.is_empty() {
                    return Err(format!("`{english}` has no English meaning outside parentheses"));
                }
                let part = if article.is_some() {
                    PartOfSpeech::Noun
                } else if meanings[0].starts_with("to ") {
                    PartOfSpeech::Verb
                } else {
                    PartOfSpeech::Other
                };
                Ok(Word {
                    key,
                    alternatives,
                    articles: article.into_iter().collect(),
                    plural: plural.clone(),
                    plural_only,
                    glosses: vec![english.trim().to_string()],
                    meanings,
                    note,
                    extra: extra.clone(),
                    part,
                    level: lesson.level,
                    lessons: vec![lesson.id.clone()],
                    topics: topic.into_iter().collect(),
                })
            })
            .collect()
    }
}

/// Splits `tragen (du trägst, er trägt)` into the answer and its note, and
/// `gern (oder gerne)` into the answer and its alternatives.
fn parse_german(cell: &str) -> Result<(String, Vec<String>, Option<String>), String> {
    let mut rest = cell.trim();
    let mut notes = Vec::new();
    let mut alternatives = Vec::new();

    // Peel trailing `(…)` groups and a trailing `+ Dativ` off the end, in any order.
    loop {
        if let Some(open) = rest.rfind(" (")
            && let Some(inner) = rest[open + 2..].strip_suffix(')')
        {
            match inner.strip_prefix("oder ") {
                Some(others) => {
                    alternatives.splice(0..0, others.split(", ").map(|s| s.trim().to_string()));
                }
                None => notes.insert(0, inner.trim().to_string()),
            }
            rest = rest[..open].trim();
        } else if let Some(pos) = rest.rfind(" + ")
            && !rest[pos..].contains(['(', ')'])
        {
            notes.insert(0, rest[pos + 1..].trim().to_string());
            rest = rest[..pos].trim();
        } else {
            break;
        }
    }

    if rest.is_empty() || rest.contains([',', ';', '(', ')', '/']) {
        return Err(format!(
            "`{rest}` isn't one word: write one word per row, alternatives as `(oder …)` and notes in a trailing `(…)`"
        ));
    }
    let note = (!notes.is_empty()).then(|| notes.join("; "));
    Ok((rest.to_string(), alternatives, note))
}

/// The accepted meanings of an English cell: split at `,` and `;`, without parentheses.
pub(super) fn parse_meanings(cell: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut depth = 0;
    for c in cell.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    plain
        .split([',', ';'])
        .map(|meaning| meaning.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|meaning| !meaning.is_empty() && !meaning.contains(['=', '…']))
        .collect()
}

fn strip_emphasis(cell: &str) -> String {
    cell.replace('*', "").trim().to_string()
}

#[cfg(test)]
#[path = "vocabulary_tests.rs"]
mod tests;
