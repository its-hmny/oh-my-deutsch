//! Static learning content, embedded at compile time from `content/`.
//!
//! The files are parsed once on first access; call [`get`] anywhere.

pub mod lessons;
pub mod vocabulary;

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// CEFR level of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    A1,
    A2,
    B1,
    B2,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::A1, Level::A2, Level::B1, Level::B2];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.as_str() == value)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Level::A1 => "A1",
            Level::A2 => "A2",
            Level::B1 => "B1",
            Level::B2 => "B2",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Article {
    Der,
    Die,
    Das,
}

impl Article {
    pub fn as_str(self) -> &'static str {
        match self {
            Article::Der => "der",
            Article::Die => "die",
            Article::Das => "das",
        }
    }
}

/// Vocabulary topics, following the lesson units' domains: `(id, label, what it covers)`.
/// Every noun has one; see `docs/design/drill-setup.md`.
pub const TOPICS: [(&str, &str, &str); 13] = [
    ("people", "People", "family, friends, people"),
    ("things", "Things", "everyday objects, colours"),
    ("time", "Time", "days, months, seasons, the clock"),
    ("leisure", "Leisure", "hobbies, free time, sport"),
    ("food", "Food", "food, drink, cooking"),
    ("home", "Home", "house, rooms, furniture"),
    ("body", "Body", "clothes, the body, health"),
    ("work", "Work", "jobs, the office, careers"),
    ("travel", "Travel", "the city, transport, holidays"),
    ("nature", "Nature", "weather, animals, the environment"),
    ("feelings", "Feelings", "feelings, character, relationships"),
    ("education", "Education", "school, studies, media, technology"),
    ("society", "Society", "money, politics, culture, science"),
];

/// An entry of `content/drills/nouns.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Noun {
    pub word: String,
    pub article: Article,
    pub plural: Option<String>,
    pub en: String,
    /// One of [`TOPICS`].
    pub topic: String,
    pub level: Level,
    pub hint: Option<String>,
    /// Short, stable name of the gender rule in `hint`, e.g. `"-ung"`; groups nouns in Progress.
    pub rule: Option<String>,
}

/// An entry of `content/drills/prefix_verbs.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct PrefixVerb {
    /// May carry a disambiguator, e.g. `"umfahren (trennbar)"`.
    pub verb: String,
    pub base: String,
    pub prefix: String,
    pub separable: bool,
    /// Accepted English answers, most common first, each `"to ..."`.
    pub meanings: Vec<String>,
    pub example_de: String,
    pub example_en: String,
    pub level: Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerbKind {
    Strong,
    Mixed,
    Modal,
    Irregular,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Auxiliary {
    Haben,
    Sein,
    Both,
}

/// An entry of `content/drills/irregular_verbs.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct IrregularVerb {
    pub infinitive: String,
    pub en: String,
    pub kind: VerbKind,
    /// Stem vowels of infinitive–Präteritum–Partizip II, e.g. `"ei–ie–ie"`; strong verbs only.
    pub ablaut: Option<String>,
    /// er/sie/es form.
    pub praeteritum: String,
    /// Without auxiliary.
    pub partizip2: String,
    pub auxiliary: Auxiliary,
    pub present_3sg: String,
    pub level: Level,
    #[serde(default)]
    pub alt_praeteritum: Vec<String>,
    #[serde(default)]
    pub alt_partizip2: Vec<String>,
    pub note: Option<String>,
}

impl IrregularVerb {
    /// All accepted Präteritum forms, main form first.
    pub fn praeteritum_forms(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.praeteritum.as_str()).chain(self.alt_praeteritum.iter().map(String::as_str))
    }

    /// All accepted Partizip II forms, main form first.
    pub fn partizip2_forms(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.partizip2.as_str()).chain(self.alt_partizip2.iter().map(String::as_str))
    }
}

/// An entry of `content/chat/topics.toml`: a card of the chat's Topic mode.
#[derive(Clone, Debug, Deserialize)]
pub struct Topic {
    /// Unique across topics and scenarios; persisted with each conversation.
    pub key: String,
    pub title: String,
    pub level: Level,
    /// The lesson id ([`lessons::Lesson::id`]) the topic practises.
    pub lesson: Option<String>,
    /// A hint for the Partner's first line.
    pub opener: Option<String>,
}

/// An entry of `content/chat/scenarios.toml`: a role-play for the chat.
#[derive(Clone, Debug, Deserialize)]
pub struct Scenario {
    /// Unique across topics and scenarios; persisted with each conversation.
    pub key: String,
    pub title: String,
    pub level: Level,
    pub lesson: Option<String>,
    /// Where and when the scene happens.
    pub setting: String,
    /// Who the Partner plays, including du or Sie.
    pub partner_role: String,
    /// Shown to the learner; the Partner wraps up once it's reached.
    pub learner_goal: String,
}

/// All content shipped with the app.
pub struct Content {
    pub nouns: Vec<Noun>,
    pub prefix_verbs: Vec<PrefixVerb>,
    pub irregular_verbs: Vec<IrregularVerb>,
    /// The vocabulary drills' words, from the lessons' Wortschatz tables.
    pub vocabulary: Vec<vocabulary::Word>,
    /// Position of each word in `vocabulary`, by key; Progress looks words up per attempt.
    word_index: HashMap<String, usize>,
    /// Syllabus lessons, grouped into units.
    pub units: Vec<lessons::Unit>,
    /// Chat topics.
    pub topics: Vec<Topic>,
    /// Chat role-play scenarios.
    pub scenarios: Vec<Scenario>,
}

impl Content {
    /// The noun whose `word` is `word` (the articles drill's item key).
    pub fn noun(&self, word: &str) -> Option<&Noun> {
        self.nouns.iter().find(|noun| noun.word == word)
    }

    /// The prefix verb whose `verb` is `verb` (the prefix verbs drill's item key).
    pub fn prefix_verb(&self, verb: &str) -> Option<&PrefixVerb> {
        self.prefix_verbs.iter().find(|entry| entry.verb == verb)
    }

    /// The irregular verb whose `infinitive` is `infinitive` (the irregular verbs drill's item key).
    pub fn irregular_verb(&self, infinitive: &str) -> Option<&IrregularVerb> {
        self.irregular_verbs.iter().find(|verb| verb.infinitive == infinitive)
    }

    /// The vocabulary word whose `key` is `key` (the vocabulary drills' item key).
    pub fn word(&self, key: &str) -> Option<&vocabulary::Word> {
        self.word_index.get(key).map(|&ix| &self.vocabulary[ix])
    }

    /// The lesson whose id is `id`.
    pub fn lesson(&self, id: &str) -> Option<&lessons::Lesson> {
        self.units.iter().flat_map(|unit| &unit.lessons).find(|lesson| lesson.id == id)
    }

    pub fn topic(&self, key: &str) -> Option<&Topic> {
        self.topics.iter().find(|topic| topic.key == key)
    }

    pub fn scenario(&self, key: &str) -> Option<&Scenario> {
        self.scenarios.iter().find(|scenario| scenario.key == key)
    }
}

pub fn get() -> &'static Content {
    static CONTENT: OnceLock<Content> = OnceLock::new();
    CONTENT.get_or_init(|| {
        #[derive(Deserialize)]
        struct Nouns {
            nouns: Vec<Noun>,
        }
        #[derive(Deserialize)]
        struct Verbs<T> {
            verbs: Vec<T>,
        }
        #[derive(Deserialize)]
        struct Topics {
            topics: Vec<Topic>,
        }
        #[derive(Deserialize)]
        struct Scenarios {
            scenarios: Vec<Scenario>,
        }

        let nouns: Nouns = parse("drills/nouns.toml", include_str!("../../content/drills/nouns.toml"));
        let prefix: Verbs<PrefixVerb> =
            parse("drills/prefix_verbs.toml", include_str!("../../content/drills/prefix_verbs.toml"));
        let irregular: Verbs<IrregularVerb> =
            parse("drills/irregular_verbs.toml", include_str!("../../content/drills/irregular_verbs.toml"));
        let topics: Topics = parse("chat/topics.toml", include_str!("../../content/chat/topics.toml"));
        let scenarios: Scenarios = parse("chat/scenarios.toml", include_str!("../../content/chat/scenarios.toml"));

        let units = lessons::load().unwrap_or_else(|err| panic!("invalid lesson: {err}"));
        let vocabulary = vocabulary::from_lessons(&units, &nouns.nouns)
            .unwrap_or_else(|err| panic!("invalid Wortschatz table:\n{err}"));

        Content {
            nouns: nouns.nouns,
            prefix_verbs: prefix.verbs,
            irregular_verbs: irregular.verbs,
            word_index: vocabulary.iter().enumerate().map(|(ix, word)| (word.key.clone(), ix)).collect(),
            vocabulary,
            units,
            topics: topics.topics,
            scenarios: scenarios.scenarios,
        }
    })
}

fn parse<T: serde::de::DeserializeOwned>(name: &str, source: &str) -> T {
    toml::from_str(source).unwrap_or_else(|err| panic!("invalid content/{name}: {err}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn content_parses() {
        let content = super::get();
        assert!(!content.nouns.is_empty());
        assert!(!content.prefix_verbs.is_empty());
        assert!(!content.irregular_verbs.is_empty());
    }

    #[test]
    fn rules_and_ablaut_are_complete() {
        let content = super::get();
        for noun in &content.nouns {
            assert_eq!(noun.hint.is_some(), noun.rule.is_some(), "{}: a hint needs a rule and vice versa", noun.word);
        }
        for verb in &content.irregular_verbs {
            let strong = verb.kind == super::VerbKind::Strong;
            assert_eq!(
                strong,
                verb.ablaut.is_some(),
                "{}: strong verbs, and only they, have an ablaut",
                verb.infinitive
            );
        }
    }

    #[test]
    fn noun_topics_are_listed() {
        for noun in &super::get().nouns {
            assert!(
                super::TOPICS.iter().any(|(id, ..)| *id == noun.topic),
                "{}: unknown topic {}",
                noun.word,
                noun.topic
            );
        }
    }

    #[test]
    fn vocabulary_agrees_with_nouns() {
        let content = super::get();
        assert!(content.vocabulary.len() > 1000);
        let mut problems = Vec::new();
        for word in content.vocabulary.iter().filter(|word| !word.articles.is_empty()) {
            let Some(noun) = content.noun(&word.key) else { continue };
            if !word.articles.contains(&noun.article) {
                problems.push(format!(
                    "{}: {:?} in the lessons, {} in nouns.toml",
                    word.key,
                    word.articles,
                    noun.article.as_str()
                ));
            }
            if let (Some(lesson), Some(toml)) = (&word.plural, &noun.plural)
                && lesson != toml
            {
                problems.push(format!("{}: plural {lesson} in the lessons, {toml} in nouns.toml", word.key));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn chat_topics_are_consistent() {
        let content = super::get();
        assert!(!content.topics.is_empty() && !content.scenarios.is_empty());

        let keys = content.topics.iter().map(|topic| &topic.key).chain(content.scenarios.iter().map(|s| &s.key));
        let mut seen = std::collections::HashSet::new();
        for key in keys {
            assert!(seen.insert(key), "duplicate chat topic key {key}");
        }

        let lessons: Vec<&str> =
            content.units.iter().flat_map(|unit| &unit.lessons).map(|lesson| lesson.id.as_str()).collect();
        let links = content
            .topics
            .iter()
            .filter_map(|t| t.lesson.as_ref())
            .chain(content.scenarios.iter().filter_map(|s| s.lesson.as_ref()));
        for lesson in links {
            assert!(lessons.contains(&lesson.as_str()), "unknown lesson {lesson}");
        }
    }
}
