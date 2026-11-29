//! Checking rules for lesson exercises.

use super::check::{Verdict, check_sentence};
use crate::content::lessons::ExerciseKind;

/// Checks a typed answer of an exercise group of the given kind.
///
/// Translations tolerate small typos; everything else must match exactly
/// (ignoring case, punctuation, and ae/oe/ue/ss for umlauts and ß).
pub fn check_typed(kind: ExerciseKind, answer: &str, accepted: &[String]) -> Verdict {
    let tolerate_typos = kind == ExerciseKind::Uebersetze;
    check_sentence(answer, accepted.iter().map(String::as_str), tolerate_typos)
}
