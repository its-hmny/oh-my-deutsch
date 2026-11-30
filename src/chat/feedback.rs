//! The Tutor's output: feedback on a learner message, or a "Wie sagt man…?" answer.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What kind of mistake an issue is. The string form is stored in `chat_issues`, so don't rename it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Article,
    Gender,
    Plural,
    Case,
    VerbForm,
    Auxiliary,
    Conjugation,
    WordOrder,
    Agreement,
    Preposition,
    Spelling,
    Capitalisation,
    Vocabulary,
    Style,
}

impl Category {
    pub const ALL: [Category; 14] = [
        Category::Article,
        Category::Gender,
        Category::Plural,
        Category::Case,
        Category::VerbForm,
        Category::Auxiliary,
        Category::Conjugation,
        Category::WordOrder,
        Category::Agreement,
        Category::Preposition,
        Category::Spelling,
        Category::Capitalisation,
        Category::Vocabulary,
        Category::Style,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Article => "article",
            Category::Gender => "gender",
            Category::Plural => "plural",
            Category::Case => "case",
            Category::VerbForm => "verb_form",
            Category::Auxiliary => "auxiliary",
            Category::Conjugation => "conjugation",
            Category::WordOrder => "word_order",
            Category::Agreement => "agreement",
            Category::Preposition => "preposition",
            Category::Spelling => "spelling",
            Category::Capitalisation => "capitalisation",
            Category::Vocabulary => "vocabulary",
            Category::Style => "style",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.as_str() == value)
    }

    /// German label, as shown on tags and focus checkboxes.
    pub fn label(self) -> &'static str {
        match self {
            Category::Article => "Artikel",
            Category::Gender => "Genus",
            Category::Plural => "Plural",
            Category::Case => "Kasus",
            Category::VerbForm => "Verbform",
            Category::Auxiliary => "Hilfsverb",
            Category::Conjugation => "Konjugation",
            Category::WordOrder => "Wortstellung",
            Category::Agreement => "Kongruenz",
            Category::Preposition => "Präposition",
            Category::Spelling => "Rechtschreibung",
            Category::Capitalisation => "Groß-/Kleinschreibung",
            Category::Vocabulary => "Wortschatz",
            Category::Style => "Stil",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Category::Article => "Article",
            Category::Gender => "Gender",
            Category::Plural => "Plural",
            Category::Case => "Case",
            Category::VerbForm => "Verb form",
            Category::Auxiliary => "Auxiliary",
            Category::Conjugation => "Conjugation",
            Category::WordOrder => "Word order",
            Category::Agreement => "Agreement",
            Category::Preposition => "Preposition",
            Category::Spelling => "Spelling",
            Category::Capitalisation => "Capitalisation",
            Category::Vocabulary => "Vocabulary",
            Category::Style => "Style",
        }
    }

    /// How the Partner prompt names the structure to practise.
    pub(super) fn practice_hint(self) -> &'static str {
        match self {
            Category::Article => "Artikel (der/die/das, ein/eine)",
            Category::Gender => "das Genus von Nomen",
            Category::Plural => "Pluralformen",
            Category::Case => "Kasus, besonders Akkusativ und Dativ",
            Category::VerbForm => "Verbformen, z. B. Partizip II und Präteritum",
            Category::Auxiliary => "das Perfekt mit „sein“ oder „haben“",
            Category::Conjugation => "die Konjugation im Präsens",
            Category::WordOrder => "die Wortstellung (Verb an Position 2, Satzklammer)",
            Category::Agreement => "die Kongruenz von Subjekt und Verb und von Adjektivendungen",
            Category::Preposition => "Präpositionen",
            Category::Spelling => "Rechtschreibung",
            Category::Capitalisation => "Groß- und Kleinschreibung",
            Category::Vocabulary => "passenden Wortschatz",
            Category::Style => "natürliche Formulierungen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// A real mistake.
    Error,
    /// Correct, but a native speaker would say it differently.
    Suggestion,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Suggestion => "suggestion",
        }
    }
}

/// The overall judgement of a learner message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Perfect,
    Suggestions,
    Errors,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    /// The words as the learner wrote them. `…` separates the parts of a split phrase.
    pub original: String,
    pub suggestion: String,
    pub category: Category,
    pub severity: Severity,
    pub explanation_de: String,
    pub explanation_en: String,
    /// Dictionary form of the word concerned, for drill links.
    #[serde(default)]
    pub lemma: Option<String>,
}

/// The Tutor's feedback on one learner message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feedback {
    /// The whole message, corrected.
    pub corrected: String,
    /// How a native speaker would say it, when that differs from `corrected`.
    #[serde(default)]
    pub natural: Option<String>,
    #[serde(default)]
    pub issues: Vec<Issue>,
}

impl Feedback {
    /// Derived from the issues, so it can't disagree with them.
    pub fn verdict(&self) -> Verdict {
        if self.issues.iter().any(|issue| issue.severity == Severity::Error) {
            Verdict::Errors
        } else if self.issues.is_empty() {
            Verdict::Perfect
        } else {
            Verdict::Suggestions
        }
    }

    pub fn error_count(&self) -> usize {
        self.issues.iter().filter(|issue| issue.severity == Severity::Error).count()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("feedback serialises")
    }

    pub fn from_json(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok()
    }
}

/// The answer to a "Wie sagt man…?" question.
#[derive(Clone, Debug, PartialEq)]
pub struct Help {
    pub german: String,
    pub note_de: Option<String>,
    pub note_en: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TutorOutput {
    Feedback(Feedback),
    Help(Help),
}

/// Reads the Tutor's structured output (see [`super::prompts::TUTOR_SCHEMA`]).
pub fn parse_tutor_output(value: Value) -> Result<TutorOutput, String> {
    #[derive(Deserialize)]
    struct Raw {
        kind: String,
        corrected: Option<String>,
        natural: Option<String>,
        #[serde(default)]
        issues: Vec<Issue>,
        german: Option<String>,
        note_de: Option<String>,
        note_en: Option<String>,
    }

    let raw: Raw = serde_json::from_value(value).map_err(|err| err.to_string())?;
    let non_empty = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
    match raw.kind.as_str() {
        "feedback" => Ok(TutorOutput::Feedback(Feedback {
            corrected: raw.corrected.ok_or("feedback without `corrected`")?,
            natural: non_empty(raw.natural),
            issues: raw.issues,
        })),
        "help" => Ok(TutorOutput::Help(Help {
            german: raw.german.ok_or("help without `german`")?,
            note_de: non_empty(raw.note_de),
            note_en: non_empty(raw.note_en),
        })),
        kind => Err(format!("unknown kind `{kind}`")),
    }
}

/// Finds where each issue sits in the learner's `text`, as byte ranges, one list per issue.
///
/// The model is unreliable with offsets, so the issue's `original` is searched
/// for instead: an exact match first, then a case-insensitive one. Each part of
/// a split phrase (`habe … gegangen`) is searched after the previous one, and an
/// occurrence already claimed by an earlier issue is skipped. An issue that
/// can't be found gets an empty list.
pub fn locate(text: &str, issues: &[Issue]) -> Vec<Vec<Range<usize>>> {
    let mut claimed: Vec<Range<usize>> = Vec::new();
    issues
        .iter()
        .map(|issue| {
            let mut ranges = Vec::new();
            let mut from = 0;
            for part in issue.original.split(['…']).flat_map(|part| part.split("...")) {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                match find_unclaimed(text, part, from, &claimed) {
                    Some(range) => {
                        from = range.end;
                        ranges.push(range);
                    }
                    None => return Vec::new(),
                }
            }
            claimed.extend(ranges.iter().cloned());
            ranges
        })
        .collect()
}

fn find_unclaimed(text: &str, needle: &str, from: usize, claimed: &[Range<usize>]) -> Option<Range<usize>> {
    let free = |range: &Range<usize>| claimed.iter().all(|c| range.end <= c.start || c.end <= range.start);
    let search = |haystack: &str, needle: &str| {
        haystack
            .match_indices(needle)
            .map(|(start, _)| start..start + needle.len())
            .filter(|range| range.start >= from)
            .find(free)
    };
    if let Some(range) = search(text, needle) {
        return Some(range);
    }
    // Lowercasing can change byte lengths (ẞ → ß); only trust offsets when it doesn't.
    let lower = text.to_lowercase();
    let needle = needle.to_lowercase();
    (lower.len() == text.len()).then(|| search(&lower, &needle)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn issue(original: &str) -> Issue {
        Issue {
            original: original.into(),
            suggestion: String::new(),
            category: Category::Case,
            severity: Severity::Error,
            explanation_de: String::new(),
            explanation_en: String::new(),
            lemma: None,
        }
    }

    #[test]
    fn locates_issues() {
        let text = "Gestern habe ich ins Kino gegangen und ein Kaffee getrunken, ein Kuchen auch.";
        let issues = [issue("habe … gegangen"), issue("ein"), issue("ein"), issue("kino"), issue("Tee")];
        let found = locate(text, &issues);
        let words = |ranges: &Vec<Range<usize>>| ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>();
        assert_eq!(words(&found[0]), ["habe", "gegangen"]);
        // Two identical issues claim different occurrences.
        assert_eq!(found[1], vec![39..42]);
        assert_eq!(found[2], vec![61..64]);
        assert_eq!(words(&found[3]), ["Kino"]);
        assert!(found[4].is_empty());
    }

    #[test]
    fn parses_tutor_output() {
        let feedback = parse_tutor_output(json!({
            "kind": "feedback",
            "verdict": "errors",
            "corrected": "Ich möchte einen Kaffee.",
            "natural": "",
            "issues": [{
                "original": "ein", "suggestion": "einen", "category": "case", "severity": "error",
                "explanation_de": "Akkusativ.", "explanation_en": "Accusative.", "lemma": "Kaffee"
            }]
        }))
        .unwrap();
        let TutorOutput::Feedback(feedback) = feedback else { panic!("not feedback") };
        assert_eq!(feedback.verdict(), Verdict::Errors);
        assert_eq!(feedback.natural, None);
        assert_eq!(Feedback::from_json(&feedback.to_json()), Some(feedback));

        let help = parse_tutor_output(json!({ "kind": "help", "german": "mit Hafermilch" })).unwrap();
        assert!(matches!(help, TutorOutput::Help(Help { german, .. }) if german == "mit Hafermilch"));

        assert!(parse_tutor_output(json!({ "kind": "feedback" })).is_err());
    }
}
