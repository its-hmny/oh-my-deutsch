//! Drill-agnostic practice logic: answer checking and session queues.

pub mod check;
pub mod lesson;
pub mod session;

/// Identifies a drill in the progress store. The string form is persisted, so don't rename it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drill {
    Articles,
    PrefixVerbs,
    IrregularVerbs,
}

impl Drill {
    pub const ALL: [Drill; 3] = [Drill::Articles, Drill::PrefixVerbs, Drill::IrregularVerbs];

    pub fn as_str(self) -> &'static str {
        match self {
            Drill::Articles => "articles",
            Drill::PrefixVerbs => "prefix_verbs",
            Drill::IrregularVerbs => "irregular_verbs",
        }
    }
}
