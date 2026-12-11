//! Answer checking for typed answers.

use crate::content::Auxiliary;

/// Outcome of checking a typed answer.
///
/// There is no typo tolerance: a near miss is often a different word ("einen"
/// for "keinen", "house" for "mouse"), so it's `Wrong`, and the views offer
/// "I was right" for a real slip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Correct,
    Wrong,
}

impl Verdict {
    pub fn is_correct(self) -> bool {
        self == Verdict::Correct
    }
}

/// Checks a German word form (e.g. a Präteritum) against the accepted forms.
///
/// Case and surrounding whitespace are ignored, and umlauts/ß may be typed as
/// ae/oe/ue/ss. Spelling must otherwise be exact: `gang` for `ging` is wrong.
pub fn check_form<'a>(answer: &str, accepted: impl IntoIterator<Item = &'a str>) -> Verdict {
    matches_any(&fold_german(answer), accepted.into_iter().map(fold_german))
}

/// Result of [`check_word`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordCheck {
    pub verdict: Verdict,
    /// The word was right, but its article isn't one of the noun's.
    pub wrong_article: bool,
}

/// Checks a German word, as [`check_form`] does, with an optional article in front.
///
/// For a noun (`articles` not empty), `Hund` and `der Hund` are both right, but
/// `die Hund` is wrong. For other words a leading article is part of the answer.
pub fn check_word<'a>(answer: &str, articles: &[&str], accepted: impl IntoIterator<Item = &'a str>) -> WordCheck {
    let trimmed = answer.trim();
    let (article, rest) = match trimmed.split_once(char::is_whitespace) {
        Some((first, rest))
            if !articles.is_empty() && ["der", "die", "das"].contains(&first.to_lowercase().as_str()) =>
        {
            (Some(first.to_lowercase()), rest)
        }
        _ => (None, trimmed),
    };
    let article_ok = article.is_none_or(|article| articles.contains(&article.as_str()));
    match check_form(rest, accepted) {
        Verdict::Correct if article_ok => WordCheck { verdict: Verdict::Correct, wrong_article: false },
        Verdict::Correct => WordCheck { verdict: Verdict::Wrong, wrong_article: true },
        _ => WordCheck { verdict: Verdict::Wrong, wrong_article: false },
    }
}

/// Checks a Partizip II answer: whether the participle is one of `accepted`,
/// and whether the auxiliary is right, if one was given. The auxiliary is
/// optional ("gegangen" or "ist gegangen"), but if given it must be the right one.
pub fn check_partizip2<'a>(
    answer: &str,
    auxiliary: Auxiliary,
    accepted: impl IntoIterator<Item = &'a str>,
) -> (bool, Option<bool>) {
    let answer = answer.trim();
    let (auxiliary_ok, participle) = match answer.split_once(char::is_whitespace) {
        Some((first, rest)) if matches!(first.to_lowercase().as_str(), "hat" | "ist") => {
            let first = first.to_lowercase();
            let ok = match auxiliary {
                Auxiliary::Haben => first == "hat",
                Auxiliary::Sein => first == "ist",
                Auxiliary::Both => true,
            };
            (Some(ok), rest)
        }
        _ => (None, answer),
    };
    (check_form(participle, accepted).is_correct(), auxiliary_ok)
}

/// Checks an English meaning against the accepted meanings.
///
/// A leading "to", punctuation, parentheses and filler words like
/// "something"/"sb" are ignored on both sides.
pub fn check_meaning<'a>(answer: &str, accepted: impl IntoIterator<Item = &'a str>) -> Verdict {
    let answer = normalize_meaning(answer);
    matches_any(&answer, accepted.into_iter().map(normalize_meaning))
}

/// Checks a German sentence (or a list of gap answers) against the accepted ones.
///
/// Like [`check_form`], plus punctuation is ignored.
pub fn check_sentence<'a>(answer: &str, accepted: impl IntoIterator<Item = &'a str>) -> Verdict {
    let answer = normalize_sentence(answer);
    matches_any(&answer, accepted.into_iter().map(normalize_sentence))
}

/// `Correct` if the normalized `answer` isn't empty and equals one of `accepted`.
fn matches_any(answer: &str, mut accepted: impl Iterator<Item = String>) -> Verdict {
    if !answer.is_empty() && accepted.any(|candidate| candidate == answer) { Verdict::Correct } else { Verdict::Wrong }
}

fn normalize_sentence(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    fold_german(&cleaned)
}

fn fold_german(s: &str) -> String {
    fold_apostrophes(s)
        .trim()
        .to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Typographic apostrophes (’ ‘) as '. Phones type ’ for ' (iOS smart punctuation).
fn fold_apostrophes(s: &str) -> String {
    s.replace(['\u{2019}', '\u{2018}'], "'")
}

const FILLER_WORDS: &[&str] = &["something", "someone", "somebody", "sth", "sb", "oneself", "one's", "a", "an", "the"];

fn normalize_meaning(s: &str) -> String {
    let lowered = fold_apostrophes(s).to_lowercase();
    let cleaned: String = lowered.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let mut words: Vec<&str> = cleaned.split_whitespace().filter(|w| !FILLER_WORDS.contains(w)).collect();
    if words.first() == Some(&"to") {
        words.remove(0);
    }
    words.join(" ")
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
