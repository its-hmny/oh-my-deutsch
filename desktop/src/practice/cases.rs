//! The cases drill: judging a picked cell of the declension grid, and the words that explain it:
//! the hint, the chain from trigger to form, and what went wrong. No GPUI, no SQL.
//!
//! The phone has the same rules in `mobile/lib/practice/cases.ts`; both run
//! `helpers/parity/cases.json`. See `docs/design/cases.md`.

use crate::content::cases::{self, Cell, Gender, Number, Sentence, Trigger};
use crate::content::{self, Noun};

/// How a picked cell was judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judgement {
    Correct,
    /// The right form in another cell. `case` and `gender` say whether the cell got them right.
    Slip {
        case: bool,
        gender: bool,
    },
    Wrong {
        case: bool,
        gender: bool,
    },
}

impl Judgement {
    pub fn is_correct(self) -> bool {
        self == Judgement::Correct
    }

    /// `correct`, `slip` or `wrong`, as the parity cases write it.
    pub fn id(self) -> &'static str {
        match self {
            Judgement::Correct => "correct",
            Judgement::Slip { .. } => "slip",
            Judgement::Wrong { .. } => "wrong",
        }
    }
}

/// One item of the drill: a sentence, its noun and the cue word in the gap.
#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    pub sentence: &'a Sentence,
    pub noun: &'a Noun,
    pub cue: &'a str,
}

impl Question<'static> {
    /// The item with key `key`, if the content still has it.
    pub fn of(key: &str) -> Option<Self> {
        let content = content::get();
        let item = content.case_item(key)?;
        let sentence = &content.case_sentences[item.sentence];
        Some(Question { sentence, noun: content.noun(&sentence.noun)?, cue: &item.cue })
    }

    /// The other half of the item's wo/wohin pair, filled in with its first cue, and why it takes
    /// its case: `("Die Vase steht auf dem Tisch.", "wo? → Dativ")`.
    pub fn compare(&self) -> Option<(String, String)> {
        let content = content::get();
        let ix = content.case_sentences.iter().position(|sentence| std::ptr::eq(sentence, self.sentence))?;
        let other = &content.case_sentences[cases::pair(&content.case_sentences, ix)?];
        let question = Question { sentence: other, noun: content.noun(&other.noun)?, cue: other.cues.first()? };
        let question_word = if other.trigger == Trigger::Wo { "wo?" } else { "wohin?" };
        Some((question.filled(), format!("{question_word} → {}", other.case().label())))
    }
}

impl Question<'_> {
    /// The right cell.
    pub fn expected(&self) -> Cell {
        Cell { case: self.sentence.case(), gender: self.sentence.gender(self.noun) }
    }

    /// The cue's form in `cell`, or `None` where it has none (*ein* in the plural).
    pub fn form_at(&self, cell: Cell) -> Option<String> {
        cases::form(self.cue, cell.case, cell.gender)
    }

    /// The right form.
    pub fn form(&self) -> String {
        self.form_at(self.expected()).unwrap_or_default()
    }

    /// The sentence with the right form in the gap.
    pub fn filled(&self) -> String {
        self.sentence.filled(&self.form())
    }

    pub fn judge(&self, picked: Cell) -> Judgement {
        let expected = self.expected();
        let (case, gender) = (picked.case == expected.case, picked.gender == expected.gender);
        if picked == expected {
            Judgement::Correct
        } else if self.form_at(picked).is_some_and(|form| form == self.form()) {
            Judgement::Slip { case, gender }
        } else {
            Judgement::Wrong { case, gender }
        }
    }

    /// The hint before answering: "Dativ · masculine".
    pub fn hint(&self) -> String {
        let expected = self.expected();
        format!("{} · {}", expected.case.label(), expected.gender.english())
    }

    /// Why the noun takes its case, without naming it: "auf + wo? (stehen: a position)".
    pub fn reason(&self) -> String {
        let verb = self.sentence.verb.as_deref().unwrap_or("the verb");
        let prep = self.sentence.prep.as_deref().unwrap_or("the preposition");
        match self.sentence.trigger {
            Trigger::Subject => "the subject (wer? was?)".into(),
            Trigger::Predicate => {
                format!("after {}, like the subject", self.sentence.verb.as_deref().unwrap_or("sein"))
            }
            Trigger::Object => format!("the direct object of {verb} (wen? was?)"),
            Trigger::DativeVerb => format!("{verb}: a verb with a wem? object"),
            Trigger::IndirectObject => format!("{verb}: the person who gets something (wem?)"),
            Trigger::AkkPrep | Trigger::DatPrep => {
                format!("{prep}: one of {}", self.sentence.trigger.prepositions().unwrap_or_default().join(", "))
            }
            Trigger::Wo => format!("{prep} + wo? ({verb}: a position)"),
            Trigger::Wohin => format!("{prep} + wohin? ({verb}: a movement)"),
            Trigger::GenPrep => {
                format!("{prep}: one of {}", self.sentence.trigger.prepositions().unwrap_or_default().join(", "))
            }
            Trigger::Genitive => "whose? (wessen?)".into(),
        }
    }

    /// The noun with its article and its gender: "der Tisch · masculine", "die Tische · plural".
    pub fn gender_line(&self) -> String {
        match (self.sentence.number, &self.noun.plural) {
            (Number::Plural, Some(plural)) => format!("die {plural} · plural"),
            _ => format!(
                "{} {} · {}",
                self.noun.article.as_str(),
                self.noun.word,
                Gender::from(self.noun.article).english()
            ),
        }
    }

    /// The chain from trigger to form, as `(label, value)` rows for the details card.
    pub fn chain(&self) -> Vec<(&'static str, String)> {
        vec![
            ("Trigger", self.reason()),
            ("Case", self.expected().case.label().to_string()),
            ("Gender", self.gender_line()),
            ("Form", format!("{} → {}", self.cue, self.form())),
        ]
    }

    /// What went wrong with `picked`, one sentence per line; empty if it's right.
    pub fn diagnosis(&self, picked: Cell) -> Vec<String> {
        let expected = self.expected();
        let case_line = format!("{} → {}.", self.reason(), expected.case.label());
        let gender_line = self.gender_mistake(picked.gender);
        match self.judge(picked) {
            Judgement::Correct => Vec::new(),
            Judgement::Slip { case, gender } => {
                let mut lines =
                    vec![format!("Here {} is {}, not {}.", self.form(), cell_words(expected), cell_words(picked))];
                if !case {
                    lines.push(capitalise(&case_line));
                }
                if !gender {
                    lines.push(gender_line);
                }
                lines
            }
            Judgement::Wrong { case: true, gender: _ } => vec![format!("Right case, but {gender_line}")],
            Judgement::Wrong { case: false, gender: true } => vec![format!("Right gender, but {case_line}")],
            Judgement::Wrong { case: false, gender: false } => vec![capitalise(&case_line), gender_line],
        }
    }

    /// Why `picked` is the wrong column: "Tisch is masculine: der Tisch."
    fn gender_mistake(&self, picked: Gender) -> String {
        let word = &self.noun.word;
        match self.sentence.number {
            Number::Singular if picked == Gender::Plural => format!("{word} is singular here."),
            Number::Plural => format!("{word} is plural here: die {}.", self.noun.plural.as_deref().unwrap_or(word)),
            Number::Singular => {
                let gender = Gender::from(self.noun.article).english();
                let rule = self.noun.hint.as_deref().map(|hint| format!(" ({hint})")).unwrap_or_default();
                format!("{word} is {gender}: {} {word}{rule}.", self.noun.article.as_str())
            }
        }
    }
}

/// "Dativ masculine".
fn cell_words(cell: Cell) -> String {
    format!("{} {}", cell.case.label(), cell.gender.english())
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
#[path = "cases_tests.rs"]
mod tests;
