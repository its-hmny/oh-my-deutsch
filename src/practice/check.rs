//! Answer checking for typed answers.

/// Outcome of checking a typed answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Correct,
    /// Counts as correct, but contains a typo; `expected` is the answer it matched.
    Close { expected: String },
    Wrong,
}

impl Verdict {
    pub fn is_correct(&self) -> bool {
        !matches!(self, Verdict::Wrong)
    }
}

/// Checks a German word form (e.g. a Präteritum) against the accepted forms.
///
/// Case and surrounding whitespace are ignored, and umlauts/ß may be typed as
/// ae/oe/ue/ss. Spelling must otherwise be exact: `gang` for `ging` is wrong.
pub fn check_form<'a>(answer: &str, accepted: impl IntoIterator<Item = &'a str>) -> Verdict {
    let answer = fold_german(answer);
    if !answer.is_empty() && accepted.into_iter().any(|form| fold_german(form) == answer) {
        Verdict::Correct
    } else {
        Verdict::Wrong
    }
}

/// Checks an English meaning against the accepted meanings, tolerating typos.
///
/// A leading "to", punctuation, parentheses and filler words like
/// "something"/"sb" are ignored on both sides.
pub fn check_meaning<'a>(answer: &str, accepted: impl IntoIterator<Item = &'a str>) -> Verdict {
    let answer = normalize_meaning(answer);
    if answer.is_empty() {
        return Verdict::Wrong;
    }

    let mut best: Option<(usize, &str)> = None;
    for meaning in accepted {
        let candidate = normalize_meaning(meaning);
        if candidate == answer {
            return Verdict::Correct;
        }
        let distance = strsim::levenshtein(&candidate, &answer);
        if distance <= typo_budget(&candidate) && best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, meaning));
        }
    }

    match best {
        Some((_, expected)) => Verdict::Close { expected: expected.to_string() },
        None => Verdict::Wrong,
    }
}

fn typo_budget(word: &str) -> usize {
    match word.chars().count() {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

fn fold_german(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const FILLER_WORDS: &[&str] = &["something", "someone", "somebody", "sth", "sb", "oneself", "one's", "a", "an", "the"];

fn normalize_meaning(s: &str) -> String {
    let lowered = s.to_lowercase();
    let cleaned: String = lowered
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
        .collect();
    let mut words: Vec<&str> = cleaned.split_whitespace().filter(|w| !FILLER_WORDS.contains(w)).collect();
    if words.first() == Some(&"to") {
        words.remove(0);
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms() {
        assert_eq!(check_form("Ging", ["ging"]), Verdict::Correct);
        assert_eq!(check_form("ass", ["aß"]), Verdict::Correct);
        assert_eq!(check_form("fing  an", ["fing an"]), Verdict::Correct);
        assert_eq!(check_form("sendete", ["sandte", "sendete"]), Verdict::Correct);
        assert_eq!(check_form("gang", ["ging"]), Verdict::Wrong);
        assert_eq!(check_form("", ["ging"]), Verdict::Wrong);
    }

    #[test]
    fn meanings() {
        let accepted = ["to kill", "to murder"];
        assert_eq!(check_meaning("kill", accepted), Verdict::Correct);
        assert_eq!(check_meaning("To Murder!", accepted), Verdict::Correct);
        assert_eq!(check_meaning("murdr", accepted), Verdict::Close { expected: "to murder".into() });
        assert_eq!(check_meaning("to teach", accepted), Verdict::Wrong);
        assert_eq!(check_meaning("look after", ["to look after (someone)"]), Verdict::Correct);
        assert_eq!(check_meaning("", accepted), Verdict::Wrong);
    }
}
