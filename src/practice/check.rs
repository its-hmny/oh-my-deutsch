//! Answer checking for typed answers.

/// Outcome of checking a typed answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Correct,
    /// Counts as correct, but contains a typo; `expected` is the answer it matched.
    Close {
        expected: String,
    },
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

/// Checks a German sentence (or a list of gap answers) against the accepted ones.
///
/// Like [`check_form`], plus punctuation is ignored. With `tolerate_typos`, a
/// small edit distance (about one per ten letters) still counts, as [`Verdict::Close`].
pub fn check_sentence<'a>(answer: &str, accepted: impl IntoIterator<Item = &'a str>, tolerate_typos: bool) -> Verdict {
    let answer = normalize_sentence(answer);
    if answer.is_empty() {
        return Verdict::Wrong;
    }

    let mut best: Option<(usize, &str)> = None;
    for sentence in accepted {
        let candidate = normalize_sentence(sentence);
        if candidate == answer {
            return Verdict::Correct;
        }
        if tolerate_typos {
            let distance = strsim::levenshtein(&candidate, &answer);
            let budget = (candidate.chars().count() / 10).clamp(1, 4);
            if distance <= budget && best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, sentence));
            }
        }
    }

    match best {
        Some((_, expected)) => Verdict::Close { expected: expected.to_string() },
        None => Verdict::Wrong,
    }
}

fn normalize_sentence(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    fold_german(&cleaned)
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
    let cleaned: String = lowered.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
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
    fn words() {
        let check =
            |answer, articles: &[&str], accepted: &[&str]| check_word(answer, articles, accepted.iter().copied());
        let right = WordCheck { verdict: Verdict::Correct, wrong_article: false };
        assert_eq!(check("Hund", &["der"], &["Hund"]), right);
        assert_eq!(check("der  hund", &["der"], &["Hund"]), right);
        assert_eq!(check("Die Deutsche", &["der", "die"], &["Deutsche"]), right);
        assert_eq!(check("die Hund", &["der"], &["Hund"]), WordCheck { verdict: Verdict::Wrong, wrong_article: true });
        assert_eq!(
            check("der Katze", &["die"], &["Hund"]),
            WordCheck { verdict: Verdict::Wrong, wrong_article: false }
        );
        assert_eq!(check("Muetze", &["die"], &["Mütze"]), right);
        assert_eq!(check("der beste Freund", &[], &["der beste Freund"]), right);
        assert_eq!(check("gerne", &[], &["gern", "gerne"]), right);
        assert_eq!(check("der", &["der"], &["Hund"]).verdict, Verdict::Wrong);
    }

    #[test]
    fn sentences() {
        let accepted = ["Morgens trinkt sie Tee.", "Sie trinkt morgens Tee."];
        assert_eq!(check_sentence("sie trinkt morgens tee", accepted, false), Verdict::Correct);
        assert_eq!(check_sentence("Trinkt sie morgens Tee?", accepted, false), Verdict::Wrong);
        assert_eq!(check_sentence("komme bin", ["komme, bin"], false), Verdict::Correct);
        assert_eq!(
            check_sentence("Ich möchte einen Kafee, bitte", ["Ich möchte einen Kaffee, bitte."], true),
            Verdict::Close { expected: "Ich möchte einen Kaffee, bitte.".into() }
        );
        assert_eq!(check_sentence("Ich möchte einen Kafee", ["Ich möchte einen Kaffee."], false), Verdict::Wrong);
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
