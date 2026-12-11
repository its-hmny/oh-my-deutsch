//! The mobile app's content bundle: everything in `content/`, parsed. The JSON is these
//! types serialized, and `types.ts` is generated from them.
//!
//! The types mirror `oh_my_deutsch_content`'s, with camelCase fields and the lesson Markdown
//! as [`Block`]s. The conversions destructure every source type, so a new field there fails
//! to compile here until it's exported or left out on purpose.

use oh_my_deutsch_content as content;
use serde::Serialize;
use ts_rs::TS;

use crate::markdown::{self, Block, Inline};

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    /// The project's version (`Cargo.toml`), shared by the desktop and the mobile app.
    pub version: String,
    pub course: Course,
    pub drills: Drills,
    pub chat: Chat,
}

#[derive(Clone, Copy, Serialize, TS)]
pub enum Level {
    A1,
    A2,
    B1,
    B2,
    C1,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Course {
    /// In course order.
    pub units: Vec<Unit>,
    /// Every lesson, in course order.
    pub lessons: Vec<Lesson>,
}

/// A themed group of lessons, e.g. `01 · Erste Schritte`.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    /// Directory name, e.g. `"01-erste-schritte"`.
    pub id: String,
    /// E.g. `"Erste Schritte (first steps)"`.
    pub title: String,
    /// Its lessons' ids, in order.
    pub lessons: Vec<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Lesson {
    /// `"<unit id>/<file stem>"`, e.g. `"01-erste-schritte/03-pronomen-und-sein"`. The
    /// lesson's progress key.
    pub id: String,
    /// Its unit's id.
    pub unit: String,
    pub title: String,
    pub level: Level,
    pub kind: LessonKind,
    /// The vocabulary topic of its Wortschatz words, one of `drills.topics`' ids.
    pub topic: Option<String>,
    pub summary: String,
    /// What the learner reads, before the exercises. Its `##` headings are the sections
    /// Explanation, Beispiele and (optionally) Wortschatz.
    pub body: Vec<Block>,
    pub exercises: Vec<ExerciseGroup>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LessonKind {
    Grammar,
    Vocabulary,
    Conversation,
}

/// The exercise types; see `content/lessons/README.md`.
#[derive(Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExerciseKind {
    /// Lücke: fill in the gap(s). Typed items.
    Luecke,
    /// Auswahl: multiple choice. Choice items.
    Auswahl,
    /// Übersetze: translate into German. Typed items.
    Uebersetze,
    /// Ordne: put the words in order. Typed items.
    Ordne,
    /// Umformen: rewrite following the hint. Typed items.
    Umformen,
    /// Konjugiere: a conjugation table; the prompt is the person. Typed items.
    Konjugiere,
    /// Zuordnen: match pairs. Pair items.
    Zuordnen,
    /// Lesen: questions on `text`. TrueFalse, choice or typed items.
    Lesen,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseGroup {
    pub kind: ExerciseKind,
    /// The heading after the colon, e.g. `"Fill in the verb"` or `"sein (Präsens)"`.
    pub instructions: String,
    /// The reading text of a `Lesen` group, one line per source line.
    pub text: Option<Vec<Block>>,
    pub items: Vec<Item>,
}

/// One question. Prompts, options and pairs are plain text, as written.
#[derive(Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Item {
    /// A typed answer. A `___` in the prompt is a gap; a multi-gap answer separates the gaps
    /// with `, `.
    Typed {
        prompt: String,
        /// Shown after the prompt, in parentheses.
        hint: Option<Vec<Inline>>,
        /// Every correct answer, main one first.
        accepted: Vec<String>,
    },
    Choice {
        prompt: String,
        options: Vec<String>,
        /// Index into `options`. (A `u32`, since ts-rs makes a `usize` a `bigint`.)
        correct: u32,
    },
    /// Shown as richtig / falsch.
    TrueFalse {
        prompt: String,
        answer: bool,
    },
    Pair {
        left: String,
        right: String,
    },
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Drills {
    /// The articles drill.
    pub nouns: Vec<Noun>,
    pub prefix_verbs: Vec<PrefixVerb>,
    pub irregular_verbs: Vec<IrregularVerb>,
    /// The vocabulary drills' words, from the lessons' Wortschatz tables.
    pub vocabulary: Vec<Word>,
    /// The vocabulary topics nouns, words and lessons refer to.
    pub topics: Vec<VocabularyTopic>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VocabularyTopic {
    pub id: String,
    pub label: String,
    /// What it covers, e.g. `"family, friends, people"`.
    pub description: String,
}

#[derive(Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Article {
    Der,
    Die,
    Das,
}

/// An entry of `content/drills/nouns.toml`. `word` is the item key.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Noun {
    pub word: String,
    pub article: Article,
    pub plural: Option<String>,
    pub en: String,
    /// One of `drills.topics`' ids.
    pub topic: String,
    pub level: Level,
    pub hint: Option<String>,
    /// Short, stable name of the gender rule in `hint`, e.g. `"-ung"`.
    pub rule: Option<String>,
}

/// An entry of `content/drills/prefix_verbs.toml`. `verb` is the item key.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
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

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum VerbKind {
    Strong,
    Mixed,
    Modal,
    Irregular,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Auxiliary {
    Haben,
    Sein,
    Both,
}

/// An entry of `content/drills/irregular_verbs.toml`. `infinitive` is the item key.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IrregularVerb {
    pub infinitive: String,
    pub en: String,
    pub kind: VerbKind,
    /// Stem vowels, e.g. `"ei–ie–ie"`; strong verbs only.
    pub ablaut: Option<String>,
    /// er/sie/es form.
    pub praeteritum: String,
    /// Without auxiliary.
    pub partizip2: String,
    pub auxiliary: Auxiliary,
    pub present3sg: String,
    pub level: Level,
    /// Other accepted Präteritum forms.
    pub alt_praeteritum: Vec<String>,
    /// Other accepted Partizip II forms.
    pub alt_partizip2: Vec<String>,
    pub note: Option<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PartOfSpeech {
    Noun,
    Verb,
    Other,
}

/// A word of the vocabulary drills. `key` is the item key.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    /// The German answer, e.g. `"Hund"` or `"tragen"`.
    pub key: String,
    /// Other accepted German answers.
    pub alternatives: Vec<String>,
    /// Nouns only, usually one; `der`, `die` for *Deutsche*.
    pub articles: Vec<Article>,
    /// Without article.
    pub plural: Option<String>,
    /// A plural-only noun, such as *Leute*: `key` is the plural.
    pub plural_only: bool,
    /// The English cells as the lessons write them; the first is the English → German prompt.
    pub glosses: Vec<String>,
    /// Accepted English answers, main one first.
    pub meanings: Vec<String>,
    /// Forms or usage, e.g. `"du trägst, er trägt"`.
    pub note: Option<String>,
    /// Other columns of the row, e.g. `{ column: "Gegenteil", value: "klein" }`.
    pub extra: Vec<Extra>,
    pub part: PartOfSpeech,
    /// The lowest level of the lessons that list it.
    pub level: Level,
    /// Ids of the lessons that list it, in course order.
    pub lessons: Vec<String>,
    /// Ids of `drills.topics`.
    pub topics: Vec<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Extra {
    pub column: String,
    pub value: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub topics: Vec<Topic>,
    pub scenarios: Vec<Scenario>,
}

/// A card of the chat's Topic mode.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    /// Unique across topics and scenarios.
    pub key: String,
    pub title: String,
    pub level: Level,
    /// The lesson id the topic practises.
    pub lesson: Option<String>,
    /// A hint for the Partner's first line.
    pub opener: Option<String>,
}

/// A role-play of the chat.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    /// Unique across topics and scenarios.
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

/// The TypeScript declarations of the bundle's types, with their doc comments.
pub fn typescript() -> String {
    let cfg = ts_rs::Config::new();
    let mut out = String::new();
    macro_rules! declare {
        ($($ty:ty),* $(,)?) => {$(
            out.push('\n');
            out.extend(<$ty>::docs());
            out.push_str("export ");
            out.push_str(&<$ty>::decl(&cfg));
            out.push('\n');
        )*};
    }
    declare!(
        Bundle,
        Level,
        Course,
        Unit,
        Lesson,
        LessonKind,
        Block,
        Inline,
        ExerciseGroup,
        ExerciseKind,
        Item,
        Drills,
        VocabularyTopic,
        Article,
        Noun,
        PrefixVerb,
        VerbKind,
        Auxiliary,
        IrregularVerb,
        PartOfSpeech,
        Word,
        Extra,
        Chat,
        Topic,
        Scenario,
    );
    out
}

impl Bundle {
    pub fn new(content: &content::Content) -> Result<Self, String> {
        // `..` is the private word index.
        let content::Content { nouns, prefix_verbs, irregular_verbs, vocabulary, units, topics, scenarios, .. } =
            content;
        let mut errors = Vec::new();
        let mut lessons = Vec::new();
        for unit in units {
            for lesson in &unit.lessons {
                match Lesson::new(&unit.id, lesson) {
                    Ok(lesson) => lessons.push(lesson),
                    Err(err) => errors.push(format!("{}: {err}", lesson.id)),
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
        let units = units
            .iter()
            .map(|content::lessons::Unit { id, title, lessons }| Unit {
                id: id.clone(),
                title: title.clone(),
                lessons: lessons.iter().map(|lesson| lesson.id.clone()).collect(),
            })
            .collect();
        Ok(Bundle {
            version: env!("CARGO_PKG_VERSION").to_string(),
            course: Course { units, lessons },
            drills: Drills {
                nouns: nouns.iter().map(Noun::from).collect(),
                prefix_verbs: prefix_verbs.iter().map(PrefixVerb::from).collect(),
                irregular_verbs: irregular_verbs.iter().map(IrregularVerb::from).collect(),
                vocabulary: vocabulary.iter().map(Word::from).collect(),
                topics: content::TOPICS
                    .iter()
                    .map(|(id, label, description)| VocabularyTopic {
                        id: id.to_string(),
                        label: label.to_string(),
                        description: description.to_string(),
                    })
                    .collect(),
            },
            chat: Chat {
                topics: topics.iter().map(Topic::from).collect(),
                scenarios: scenarios.iter().map(Scenario::from).collect(),
            },
        })
    }
}

impl Lesson {
    fn new(unit: &str, lesson: &content::lessons::Lesson) -> Result<Self, String> {
        let content::lessons::Lesson { id, title, level, kind, topic, summary, body, exercises } = lesson;
        Ok(Lesson {
            id: id.clone(),
            unit: unit.to_string(),
            title: title.clone(),
            level: (*level).into(),
            kind: match kind {
                content::lessons::LessonKind::Grammar => LessonKind::Grammar,
                content::lessons::LessonKind::Vocabulary => LessonKind::Vocabulary,
                content::lessons::LessonKind::Conversation => LessonKind::Conversation,
            },
            topic: topic.clone(),
            summary: summary.clone(),
            body: markdown::blocks(body)?,
            exercises: exercises
                .iter()
                .enumerate()
                .map(|(ix, group)| ExerciseGroup::new(group).map_err(|err| format!("exercise group {}: {err}", ix + 1)))
                .collect::<Result<_, _>>()?,
        })
    }
}

impl ExerciseGroup {
    fn new(group: &content::lessons::ExerciseGroup) -> Result<Self, String> {
        use content::lessons::ExerciseKind as K;
        let content::lessons::ExerciseGroup { kind, instructions, text, items } = group;
        Ok(ExerciseGroup {
            kind: match kind {
                K::Luecke => ExerciseKind::Luecke,
                K::Auswahl => ExerciseKind::Auswahl,
                K::Uebersetze => ExerciseKind::Uebersetze,
                K::Ordne => ExerciseKind::Ordne,
                K::Umformen => ExerciseKind::Umformen,
                K::Konjugiere => ExerciseKind::Konjugiere,
                K::Zuordnen => ExerciseKind::Zuordnen,
                K::Lesen => ExerciseKind::Lesen,
            },
            instructions: instructions.clone(),
            // Each line of the text is its own line, as on the desktop (`hard_breaks` in
            // desktop/src/ui/lessons/lesson.rs).
            text: text
                .as_deref()
                .map(|text| markdown::blocks(&text.lines().map(str::trim_end).collect::<Vec<_>>().join("  \n")))
                .transpose()?,
            items: items.iter().map(Item::new).collect::<Result<_, _>>()?,
        })
    }
}

impl Item {
    fn new(item: &content::lessons::Item) -> Result<Self, String> {
        use content::lessons::Item as I;
        Ok(match item {
            I::Typed { prompt, hint, accepted } => Item::Typed {
                prompt: prompt.clone(),
                hint: hint.as_deref().map(markdown::hint).transpose()?,
                accepted: accepted.clone(),
            },
            I::Choice { prompt, options, correct } => Item::Choice {
                prompt: prompt.clone(),
                options: options.clone(),
                correct: u32::try_from(*correct).map_err(|err| err.to_string())?,
            },
            I::TrueFalse { prompt, answer } => Item::TrueFalse { prompt: prompt.clone(), answer: *answer },
            I::Pair { left, right } => Item::Pair { left: left.clone(), right: right.clone() },
        })
    }
}

impl From<content::Level> for Level {
    fn from(level: content::Level) -> Self {
        match level {
            content::Level::A1 => Level::A1,
            content::Level::A2 => Level::A2,
            content::Level::B1 => Level::B1,
            content::Level::B2 => Level::B2,
            content::Level::C1 => Level::C1,
        }
    }
}

impl From<content::Article> for Article {
    fn from(article: content::Article) -> Self {
        match article {
            content::Article::Der => Article::Der,
            content::Article::Die => Article::Die,
            content::Article::Das => Article::Das,
        }
    }
}

impl From<&content::Noun> for Noun {
    fn from(noun: &content::Noun) -> Self {
        let content::Noun { word, article, plural, en, topic, level, hint, rule } = noun;
        Noun {
            word: word.clone(),
            article: (*article).into(),
            plural: plural.clone(),
            en: en.clone(),
            topic: topic.clone(),
            level: (*level).into(),
            hint: hint.clone(),
            rule: rule.clone(),
        }
    }
}

impl From<&content::PrefixVerb> for PrefixVerb {
    fn from(verb: &content::PrefixVerb) -> Self {
        let content::PrefixVerb { verb, base, prefix, separable, meanings, example_de, example_en, level } = verb;
        PrefixVerb {
            verb: verb.clone(),
            base: base.clone(),
            prefix: prefix.clone(),
            separable: *separable,
            meanings: meanings.clone(),
            example_de: example_de.clone(),
            example_en: example_en.clone(),
            level: (*level).into(),
        }
    }
}

impl From<&content::IrregularVerb> for IrregularVerb {
    fn from(verb: &content::IrregularVerb) -> Self {
        let content::IrregularVerb {
            infinitive,
            en,
            kind,
            ablaut,
            praeteritum,
            partizip2,
            auxiliary,
            present_3sg,
            level,
            alt_praeteritum,
            alt_partizip2,
            note,
        } = verb;
        IrregularVerb {
            infinitive: infinitive.clone(),
            en: en.clone(),
            kind: match kind {
                content::VerbKind::Strong => VerbKind::Strong,
                content::VerbKind::Mixed => VerbKind::Mixed,
                content::VerbKind::Modal => VerbKind::Modal,
                content::VerbKind::Irregular => VerbKind::Irregular,
            },
            ablaut: ablaut.clone(),
            praeteritum: praeteritum.clone(),
            partizip2: partizip2.clone(),
            auxiliary: match auxiliary {
                content::Auxiliary::Haben => Auxiliary::Haben,
                content::Auxiliary::Sein => Auxiliary::Sein,
                content::Auxiliary::Both => Auxiliary::Both,
            },
            present3sg: present_3sg.clone(),
            level: (*level).into(),
            alt_praeteritum: alt_praeteritum.clone(),
            alt_partizip2: alt_partizip2.clone(),
            note: note.clone(),
        }
    }
}

impl From<&content::vocabulary::Word> for Word {
    fn from(word: &content::vocabulary::Word) -> Self {
        use content::vocabulary::PartOfSpeech as P;
        let content::vocabulary::Word {
            key,
            alternatives,
            articles,
            plural,
            plural_only,
            glosses,
            meanings,
            note,
            extra,
            part,
            level,
            lessons,
            topics,
        } = word;
        Word {
            key: key.clone(),
            alternatives: alternatives.clone(),
            articles: articles.iter().map(|&article| article.into()).collect(),
            plural: plural.clone(),
            plural_only: *plural_only,
            glosses: glosses.clone(),
            meanings: meanings.clone(),
            note: note.clone(),
            extra: extra.iter().map(|(column, value)| Extra { column: column.clone(), value: value.clone() }).collect(),
            part: match part {
                P::Noun => PartOfSpeech::Noun,
                P::Verb => PartOfSpeech::Verb,
                P::Other => PartOfSpeech::Other,
            },
            level: (*level).into(),
            lessons: lessons.clone(),
            topics: topics.iter().map(|topic| topic.to_string()).collect(),
        }
    }
}

impl From<&content::Topic> for Topic {
    fn from(topic: &content::Topic) -> Self {
        let content::Topic { key, title, level, lesson, opener } = topic;
        Topic {
            key: key.clone(),
            title: title.clone(),
            level: (*level).into(),
            lesson: lesson.clone(),
            opener: opener.clone(),
        }
    }
}

impl From<&content::Scenario> for Scenario {
    fn from(scenario: &content::Scenario) -> Self {
        let content::Scenario { key, title, level, lesson, setting, partner_role, learner_goal } = scenario;
        Scenario {
            key: key.clone(),
            title: title.clone(),
            level: (*level).into(),
            lesson: lesson.clone(),
            setting: setting.clone(),
            partner_role: partner_role.clone(),
            learner_goal: learner_goal.clone(),
        }
    }
}
