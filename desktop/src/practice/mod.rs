//! Drill-agnostic practice logic: answer checking, session queues and drill setups.

pub mod check;
pub mod lesson;
pub mod review;
pub mod session;
pub mod setup;

/// Identifies a drill in the progress store. The string form is persisted, so don't rename it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drill {
    Articles,
    PrefixVerbs,
    IrregularVerbs,
    /// Vocabulary, English → German: type the German word.
    VocabularyEnDe,
    /// Vocabulary, German → English: type the English meaning.
    VocabularyDeEn,
    /// Lesson review (Wiederholung): single exercise items from the lessons done.
    LessonReview,
}

impl Drill {
    pub const ALL: [Drill; 6] = [
        Drill::Articles,
        Drill::PrefixVerbs,
        Drill::IrregularVerbs,
        Drill::VocabularyEnDe,
        Drill::VocabularyDeEn,
        Drill::LessonReview,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Drill::Articles => "articles",
            Drill::PrefixVerbs => "prefix_verbs",
            Drill::IrregularVerbs => "irregular_verbs",
            Drill::VocabularyEnDe => "vocabulary_en_de",
            Drill::VocabularyDeEn => "vocabulary_de_en",
            Drill::LessonReview => "lesson_review",
        }
    }

    /// The drill whose [`Self::as_str`] is `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|drill| drill.as_str() == name)
    }
}
