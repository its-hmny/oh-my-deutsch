//! The cases drill's grammar and items: sentences with a gap (`content/drills/cases.toml`), the
//! cue word to decline in the gap, and the declension table that gives the answer.
//!
//! The content never writes a declined form: the trigger gives the case, the noun the gender,
//! and [`form`] the word. See `docs/design/cases.md`.

use serde::Deserialize;

use crate::{Article, Level, Noun};

/// The four cases, in the grid's row order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Case {
    Nom,
    Akk,
    Dat,
    Gen,
}

impl Case {
    pub const ALL: [Case; 4] = [Case::Nom, Case::Akk, Case::Dat, Case::Gen];

    /// Stable id, persisted in attempts (`dat.m`) and setups.
    pub fn id(self) -> &'static str {
        match self {
            Case::Nom => "nom",
            Case::Akk => "akk",
            Case::Dat => "dat",
            Case::Gen => "gen",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|case| case.id() == id)
    }

    /// "Nominativ", as the lessons name it.
    pub fn label(self) -> &'static str {
        match self {
            Case::Nom => "Nominativ",
            Case::Akk => "Akkusativ",
            Case::Dat => "Dativ",
            Case::Gen => "Genitiv",
        }
    }

    /// "Nom", for narrow places such as the phone's grid.
    pub fn short(self) -> &'static str {
        match self {
            Case::Nom => "Nom",
            Case::Akk => "Akk",
            Case::Dat => "Dat",
            Case::Gen => "Gen",
        }
    }

    fn row(self) -> usize {
        self as usize
    }
}

/// The grid's columns: the noun's gender, or the plural.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gender {
    Masc,
    Fem,
    Neut,
    Plural,
}

impl Gender {
    pub const ALL: [Gender; 4] = [Gender::Masc, Gender::Fem, Gender::Neut, Gender::Plural];

    /// Stable id, persisted in attempts (`dat.m`).
    pub fn id(self) -> &'static str {
        match self {
            Gender::Masc => "m",
            Gender::Fem => "f",
            Gender::Neut => "n",
            Gender::Plural => "pl",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|gender| gender.id() == id)
    }

    /// "Maskulin", as the lessons' tables head their columns.
    pub fn label(self) -> &'static str {
        match self {
            Gender::Masc => "Maskulin",
            Gender::Fem => "Feminin",
            Gender::Neut => "Neutrum",
            Gender::Plural => "Plural",
        }
    }

    /// "masculine", in English prose: the hint and the feedback.
    pub fn english(self) -> &'static str {
        match self {
            Gender::Masc => "masculine",
            Gender::Fem => "feminine",
            Gender::Neut => "neuter",
            Gender::Plural => "plural",
        }
    }

    /// "m", for narrow places such as the phone's grid.
    pub fn short(self) -> &'static str {
        match self {
            Gender::Masc => "m",
            Gender::Fem => "f",
            Gender::Neut => "n",
            Gender::Plural => "Pl",
        }
    }

    fn column(self) -> usize {
        self as usize
    }
}

impl From<Article> for Gender {
    fn from(article: Article) -> Self {
        match article {
            Article::Der => Gender::Masc,
            Article::Die => Gender::Fem,
            Article::Das => Gender::Neut,
        }
    }
}

/// A cell of the grid: what the learner answers with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub case: Case,
    pub gender: Gender,
}

impl Cell {
    /// `dat.m`, as attempts store it.
    pub fn id(self) -> String {
        format!("{}.{}", self.case.id(), self.gender.id())
    }

    pub fn parse(id: &str) -> Option<Self> {
        let (case, gender) = id.split_once('.')?;
        Some(Cell { case: Case::parse(case)?, gender: Gender::parse(gender)? })
    }
}

/// The definite article, by case and column.
const DEFINITE: [[&str; 4]; 4] = [
    ["der", "die", "das", "die"],
    ["den", "die", "das", "die"],
    ["dem", "der", "dem", "den"],
    ["des", "der", "des", "der"],
];

/// The endings of *ein*, *kein* and the possessives.
const EIN_ENDINGS: [[&str; 4]; 4] =
    [["", "e", "", "e"], ["en", "e", "", "e"], ["em", "er", "em", "en"], ["es", "er", "es", "er"]];

/// The endings of *dieser*, *jeder*, *welcher*.
const DER_ENDINGS: [[&str; 4]; 4] =
    [["er", "e", "es", "e"], ["en", "e", "es", "e"], ["em", "er", "em", "en"], ["es", "er", "es", "er"]];

/// How a cue word's forms are built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// der, die, das: its own table.
    Definite,
    /// ein, kein, the possessives: the stem and the *ein* endings. `ein` has no plural.
    Ein { stem: &'static str, plural: bool },
    /// dieser, jeder, welcher: the stem and the *der* endings.
    Der { stem: &'static str },
}

/// A cue word the content can use: `(cue, family, setup group)`.
pub const CUES: [(&str, Family, &str); 14] = [
    ("der", Family::Definite, "der"),
    ("ein", Family::Ein { stem: "ein", plural: false }, "ein"),
    ("kein", Family::Ein { stem: "kein", plural: true }, "kein"),
    ("mein", Family::Ein { stem: "mein", plural: true }, "possessive"),
    ("dein", Family::Ein { stem: "dein", plural: true }, "possessive"),
    ("sein", Family::Ein { stem: "sein", plural: true }, "possessive"),
    ("ihr", Family::Ein { stem: "ihr", plural: true }, "possessive"),
    ("unser", Family::Ein { stem: "unser", plural: true }, "possessive"),
    ("euer", Family::Ein { stem: "euer", plural: true }, "possessive"),
    ("Ihr", Family::Ein { stem: "Ihr", plural: true }, "possessive"),
    ("dieser", Family::Der { stem: "dies" }, "der-word"),
    ("jeder", Family::Der { stem: "jed" }, "der-word"),
    ("welcher", Family::Der { stem: "welch" }, "der-word"),
    ("mancher", Family::Der { stem: "manch" }, "der-word"),
];

/// The setup's groups of cue words: `(id, label)`.
pub const CUE_GROUPS: [(&str, &str); 5] =
    [("der", "der"), ("ein", "ein"), ("kein", "kein"), ("possessive", "Possessives"), ("der-word", "dieser, jeder …")];

/// The family of `cue`, if it's one the drill knows.
pub fn family(cue: &str) -> Option<Family> {
    CUES.iter().find(|(id, ..)| *id == cue).map(|&(_, family, _)| family)
}

/// The setup group of `cue`, one of [`CUE_GROUPS`].
pub fn cue_group(cue: &str) -> Option<&'static str> {
    CUES.iter().find(|(id, ..)| *id == cue).map(|&(.., group)| group)
}

/// `cue` declined for `case` and `gender`, or `None` where it has no form (*ein* in the plural).
pub fn form(cue: &str, case: Case, gender: Gender) -> Option<String> {
    let (row, column) = (case.row(), gender.column());
    match family(cue)? {
        Family::Definite => Some(DEFINITE[row][column].to_string()),
        Family::Ein { plural: false, .. } if gender == Gender::Plural => None,
        Family::Ein { stem, .. } => {
            let ending = EIN_ENDINGS[row][column];
            // euer drops its e before an ending: eure, eurem.
            let stem = if stem == "euer" && !ending.is_empty() { "eur" } else { stem };
            Some(format!("{stem}{ending}"))
        }
        Family::Der { stem } => Some(format!("{stem}{}", DER_ENDINGS[row][column])),
    }
}

/// Why a noun takes its case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trigger {
    /// The subject: wer? was?
    Subject,
    /// After *sein*, *werden*, *bleiben*: *Das ist ein Tisch.*
    Predicate,
    /// The direct object: wen? was?
    Object,
    /// A verb that takes a Dativ object: *helfen*, *gefallen*.
    DativeVerb,
    /// The person who gets something: *geben*, *zeigen*, *schenken*.
    IndirectObject,
    /// durch, für, gegen, ohne, um, bis.
    AkkPrep,
    /// aus, außer, bei, gegenüber, mit, nach, seit, von, zu.
    DatPrep,
    /// A two-way preposition for a position: wo?
    Wo,
    /// A two-way preposition for a movement: wohin?
    Wohin,
    /// wegen, während, trotz, statt …
    GenPrep,
    /// Whose? *das Auto des Vaters*.
    Genitive,
}

impl Trigger {
    pub const ALL: [Trigger; 11] = [
        Trigger::Subject,
        Trigger::Predicate,
        Trigger::Object,
        Trigger::DativeVerb,
        Trigger::IndirectObject,
        Trigger::AkkPrep,
        Trigger::DatPrep,
        Trigger::Wo,
        Trigger::Wohin,
        Trigger::GenPrep,
        Trigger::Genitive,
    ];

    /// The id in `cases.toml`.
    pub fn id(self) -> &'static str {
        match self {
            Trigger::Subject => "subject",
            Trigger::Predicate => "predicate",
            Trigger::Object => "object",
            Trigger::DativeVerb => "dative-verb",
            Trigger::IndirectObject => "indirect-object",
            Trigger::AkkPrep => "akk-prep",
            Trigger::DatPrep => "dat-prep",
            Trigger::Wo => "wo",
            Trigger::Wohin => "wohin",
            Trigger::GenPrep => "gen-prep",
            Trigger::Genitive => "genitive",
        }
    }

    pub fn case(self) -> Case {
        match self {
            Trigger::Subject | Trigger::Predicate => Case::Nom,
            Trigger::Object | Trigger::AkkPrep | Trigger::Wohin => Case::Akk,
            Trigger::DativeVerb | Trigger::IndirectObject | Trigger::DatPrep | Trigger::Wo => Case::Dat,
            Trigger::GenPrep | Trigger::Genitive => Case::Gen,
        }
    }

    /// The setup's trigger option, one of [`TRIGGER_GROUPS`].
    pub fn group(self) -> &'static str {
        match self {
            Trigger::Subject | Trigger::Predicate => "subject",
            Trigger::Object => "object",
            Trigger::DativeVerb | Trigger::IndirectObject => "dative",
            Trigger::AkkPrep => "akk-prep",
            Trigger::DatPrep => "dat-prep",
            Trigger::Wo | Trigger::Wohin => "two-way",
            Trigger::GenPrep | Trigger::Genitive => "genitive",
        }
    }

    /// The prepositions this trigger allows, or `None` if it isn't a preposition's.
    pub fn prepositions(self) -> Option<&'static [&'static str]> {
        match self {
            Trigger::AkkPrep => Some(&AKK_PREPOSITIONS),
            Trigger::DatPrep => Some(&DAT_PREPOSITIONS),
            Trigger::Wo | Trigger::Wohin => Some(&TWO_WAY_PREPOSITIONS),
            Trigger::GenPrep => Some(&GEN_PREPOSITIONS),
            _ => None,
        }
    }

    /// The sentence must name the verb behind the case.
    pub fn needs_verb(self) -> bool {
        matches!(self, Trigger::Object | Trigger::DativeVerb | Trigger::IndirectObject | Trigger::Wo | Trigger::Wohin)
    }
}

/// The setup's groups of triggers: `(id, label)`.
pub const TRIGGER_GROUPS: [(&str, &str); 7] = [
    ("subject", "Subject"),
    ("object", "Object"),
    ("dative", "Dativ object"),
    ("akk-prep", "Akkusativ preposition"),
    ("dat-prep", "Dativ preposition"),
    ("two-way", "Two-way preposition"),
    ("genitive", "Genitiv"),
];

pub const AKK_PREPOSITIONS: [&str; 6] = ["bis", "durch", "für", "gegen", "ohne", "um"];
pub const DAT_PREPOSITIONS: [&str; 9] = ["aus", "außer", "bei", "gegenüber", "mit", "nach", "seit", "von", "zu"];
pub const TWO_WAY_PREPOSITIONS: [&str; 9] = ["an", "auf", "hinter", "in", "neben", "über", "unter", "vor", "zwischen"];
pub const GEN_PREPOSITIONS: [&str; 6] = ["wegen", "während", "trotz", "statt", "innerhalb", "außerhalb"];

/// Preposition and article that German contracts (*in dem* → *im*), so the drill doesn't ask
/// for them uncontracted: `(preposition, form, contraction)`.
pub const CONTRACTIONS: [(&str, &str, &str); 8] = [
    ("an", "dem", "am"),
    ("an", "das", "ans"),
    ("in", "dem", "im"),
    ("in", "das", "ins"),
    ("zu", "dem", "zum"),
    ("zu", "der", "zur"),
    ("von", "dem", "vom"),
    ("bei", "dem", "beim"),
];

/// The contraction of `preposition` and `form`, if German makes one.
pub fn contraction(preposition: &str, form: &str) -> Option<&'static str> {
    CONTRACTIONS.iter().find(|(p, f, _)| *p == preposition && *f == form).map(|&(.., c)| c)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Number {
    #[default]
    Singular,
    Plural,
}

/// The gap in a sentence's text.
pub const GAP: &str = "___";

/// An entry of `content/drills/cases.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Sentence {
    /// The sentence with one [`GAP`], followed by the noun as it appears in the sentence.
    pub text: String,
    /// The noun's `word` in `nouns.toml`.
    pub noun: String,
    pub trigger: Trigger,
    /// The preposition, for the preposition triggers.
    pub prep: Option<String>,
    /// The infinitive behind the case: *sehen*, *helfen*, *stehen*.
    pub verb: Option<String>,
    /// The cue words the sentence reads naturally with.
    pub cues: Vec<String>,
    #[serde(default)]
    pub number: Number,
    pub en: String,
    pub level: Level,
}

impl Sentence {
    pub fn case(&self) -> Case {
        self.trigger.case()
    }

    /// The text before and after the gap.
    pub fn split(&self) -> (&str, &str) {
        self.text.split_once(GAP).unwrap_or((&self.text, ""))
    }

    /// The column of the answer: the noun's gender, or the plural.
    pub fn gender(&self, noun: &Noun) -> Gender {
        match self.number {
            Number::Singular => noun.article.into(),
            Number::Plural => Gender::Plural,
        }
    }

    /// The sentence with `form` in the gap, capitalised at its start.
    pub fn filled(&self, form: &str) -> String {
        let (before, after) = self.split();
        let form = if before.is_empty() { capitalise(form) } else { form.to_string() };
        format!("{before}{form}{after}")
    }
}

fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// One item of the drill: a sentence with one of its cue words.
#[derive(Clone, Debug)]
pub struct CaseItem {
    /// The Leitner key: the sentence's text, `#`, the cue.
    pub key: String,
    /// Position of the sentence in `Content::case_sentences`.
    pub sentence: usize,
    pub cue: String,
}

/// `text#cue`, the key of a sentence with a cue.
pub fn key(text: &str, cue: &str) -> String {
    format!("{text}#{cue}")
}

/// The items of `sentences`: each sentence with each of its cues, in file order.
pub fn items(sentences: &[Sentence]) -> Vec<CaseItem> {
    sentences
        .iter()
        .enumerate()
        .flat_map(|(ix, sentence)| {
            sentence.cues.iter().map(move |cue| CaseItem {
                key: key(&sentence.text, cue),
                sentence: ix,
                cue: cue.clone(),
            })
        })
        .collect()
}

/// The other half of a wo/wohin pair: the first sentence with the same noun and preposition and
/// the opposite trigger.
pub fn pair(sentences: &[Sentence], ix: usize) -> Option<usize> {
    let sentence = &sentences[ix];
    let other = match sentence.trigger {
        Trigger::Wo => Trigger::Wohin,
        Trigger::Wohin => Trigger::Wo,
        _ => return None,
    };
    sentences.iter().position(|candidate| {
        candidate.trigger == other && candidate.noun == sentence.noun && candidate.prep == sentence.prep
    })
}

#[cfg(test)]
#[path = "cases_tests.rs"]
mod tests;
