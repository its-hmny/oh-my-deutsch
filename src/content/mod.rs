//! Static learning content, embedded at compile time from `content/`.
//!
//! The files are parsed once on first access; call [`get`] anywhere.

pub mod lessons;

use std::sync::OnceLock;

use serde::Deserialize;

/// CEFR level of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Level {
    A1,
    A2,
    B1,
    B2,
}

impl Level {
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

/// An entry of `content/drills/nouns.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Noun {
    pub word: String,
    pub article: Article,
    pub plural: Option<String>,
    pub en: String,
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

/// All content shipped with the app.
pub struct Content {
    pub nouns: Vec<Noun>,
    pub prefix_verbs: Vec<PrefixVerb>,
    pub irregular_verbs: Vec<IrregularVerb>,
    /// Syllabus lessons, grouped into units.
    pub units: Vec<lessons::Unit>,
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

        let nouns: Nouns = parse("nouns.toml", include_str!("../../content/drills/nouns.toml"));
        let prefix: Verbs<PrefixVerb> =
            parse("prefix_verbs.toml", include_str!("../../content/drills/prefix_verbs.toml"));
        let irregular: Verbs<IrregularVerb> =
            parse("irregular_verbs.toml", include_str!("../../content/drills/irregular_verbs.toml"));

        Content {
            nouns: nouns.nouns,
            prefix_verbs: prefix.verbs,
            irregular_verbs: irregular.verbs,
            units: lessons::load().unwrap_or_else(|err| panic!("invalid lesson: {err}")),
        }
    })
}

fn parse<T: serde::de::DeserializeOwned>(name: &str, source: &str) -> T {
    toml::from_str(source).unwrap_or_else(|err| panic!("invalid content/drills/{name}: {err}"))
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
}
