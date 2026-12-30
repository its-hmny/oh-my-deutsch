//! A drill's tab: summary, Leitner boxes, mastery over time, accuracy by
//! category, trouble items, and the drill's own breakdowns.

use std::collections::HashMap;

use super::{Bucket, Category, Period, Range, Tally, weakest_first};
use crate::content::cases::{self as content_cases, Case, Cell, Gender};
use crate::content::review;
use crate::content::vocabulary::PartOfSpeech;
use crate::content::{self, Article, Auxiliary, Level, VerbKind};
use crate::practice::Drill;
use crate::practice::cases::{Judgement, Question};
use crate::store::{self, AttemptRow, MAX_BOX, Result, Store};

/// The trouble-items table shows at most this many rows.
const TROUBLE_ROWS: usize = 20;
/// Prefixes, gender rules and ablaut patterns get a bar when this many items share them.
const MIN_GROUP_ITEMS: usize = 3;
/// Prefixes get a bar when this many verbs share them.
const MIN_PREFIX_VERBS: usize = 5;

const LEVELS: [Level; 5] = Level::ALL;
const ARTICLES: [Article; 3] = [Article::Der, Article::Die, Article::Das];

pub struct DrillReport {
    pub total: u32,
    pub seen: u32,
    pub mastered: u32,
    pub due: u32,
    /// First-try accuracy in the period.
    pub accuracy: Tally,
    /// Items per Leitner box, box 1 first.
    pub boxes: [u32; MAX_BOX as usize],
    /// Mastered items at the end of each bucket of the period.
    pub mastery: Vec<(Bucket, u32)>,
    pub by_level: Vec<Category>,
    pub trouble: Vec<Trouble>,
    pub detail: Detail,
}

/// An item answered wrong in the period.
pub struct Trouble {
    pub item: String,
    /// What the right answer is, e.g. `"der"` or `"to give up"`.
    pub expected: String,
    /// Wrong answers in the period, retries included.
    pub wrong: u32,
    pub accuracy: Tally,
    pub leitner_box: Option<u8>,
    pub last_wrong: String,
}

pub enum Detail {
    Articles {
        /// `confusion[expected][chosen]`, in [`ARTICLES`] order (der, die, das).
        confusion: [[u32; 3]; 3],
        by_article: Vec<Category>,
        /// By gender rule, weakest first; hinted answers left out.
        by_rule: Vec<Category>,
    },
    PrefixVerbs {
        by_prefix: Vec<Category>,
        separable: Tally,
        inseparable: Tally,
        families: Vec<Family>,
    },
    Vocabulary {
        /// Nouns, verbs, other words.
        by_part: Vec<Category>,
        /// By topic, weakest first.
        by_topic: Vec<Category>,
    },
    LessonReview {
        /// By exercise type, weakest first.
        by_kind: Vec<Category>,
        /// By unit, weakest first; units without answers left out.
        by_unit: Vec<Category>,
    },
    Cases {
        /// First-try accuracy by the right cell, `[case][column]` in grid order; hinted answers left out.
        grid: Box<[[Tally; 4]; 4]>,
        /// `confusion[right case][picked case]` on the first try, in grid order.
        confusion: Box<[[u32; 4]; 4]>,
        /// By trigger group, weakest first.
        by_trigger: Vec<Category>,
        /// Wrong answers in the period (`answers`), and how many had the right form in another cell (`correct`).
        slips: Tally,
    },
    IrregularVerbs {
        /// Präteritum, Partizip II, auxiliary (when typed).
        parts: Vec<Category>,
        by_kind: Vec<Category>,
        by_ablaut: Vec<Category>,
    },
}

/// Prefix verbs sharing a base verb, e.g. *stehen*: aufstehen, verstehen, …
pub struct Family {
    pub base: String,
    pub verbs: u32,
    pub tally: Tally,
}

/// Items in a drill's content.
pub fn item_count(drill: Drill) -> usize {
    let content = content::get();
    match drill {
        Drill::Articles => content.nouns.len(),
        Drill::PrefixVerbs => content.prefix_verbs.len(),
        Drill::IrregularVerbs => content.irregular_verbs.len(),
        Drill::VocabularyEnDe | Drill::VocabularyDeEn => content.vocabulary.len(),
        Drill::LessonReview => content.review.len(),
        Drill::Cases => content.case_items.len(),
    }
}

pub fn report(store: &Store, drill: Drill, range: Range) -> Result<DrillReport> {
    let today = store.today()?;
    let period = Period::new(range, today, store.first_day()?);
    let history = store.attempts(Some(drill), None)?;
    let attempts: Vec<&AttemptRow> = history.iter().filter(|row| row.day >= period.from).collect();
    let stats = store.stats(drill)?;
    let states: HashMap<String, store::ItemState> = store.item_states(drill)?.into_iter().collect();

    let mut boxes = [0; MAX_BOX as usize];
    for state in states.values() {
        boxes[usize::from(state.leitner_box.clamp(1, MAX_BOX)) - 1] += 1;
    }

    let mut accuracy = Tally::default();
    for row in attempts.iter().filter(|row| row.first_try) {
        accuracy.add(row.correct);
    }

    let mut by_level: Vec<Category> = LEVELS.iter().map(|level| Category::new(level.as_str())).collect();
    for row in attempts.iter().filter(|row| row.first_try) {
        if let Some(level) = level_of(drill, &row.item) {
            let ix = LEVELS.iter().position(|l| *l == level).expect("every level is listed");
            by_level[ix].tally.add(row.correct);
        }
    }

    Ok(DrillReport {
        total: item_count(drill) as u32,
        seen: stats.seen,
        mastered: stats.mastered,
        due: stats.due,
        accuracy,
        boxes,
        mastery: mastery(&history, &period),
        by_level,
        trouble: trouble(drill, &attempts, &states),
        detail: match drill {
            Drill::Articles => articles(&attempts),
            Drill::PrefixVerbs => prefix_verbs(&attempts),
            Drill::IrregularVerbs => irregular_verbs(&attempts),
            Drill::VocabularyEnDe | Drill::VocabularyDeEn => vocabulary(&attempts),
            Drill::LessonReview => lesson_review(&attempts),
            Drill::Cases => cases(&attempts),
        },
    })
}

/// Mastered items at the end of each bucket, by replaying every attempt
/// through the Leitner rules from the start.
fn mastery(history: &[AttemptRow], period: &Period) -> Vec<(Bucket, u32)> {
    let buckets = period.buckets();
    let mut at_end: Vec<Option<u32>> = vec![None; buckets.len()];
    let mut boxes: HashMap<&str, u8> = HashMap::new();
    let mut mastered = 0;
    let mut before = 0;
    for row in history {
        let current = boxes.get(row.item.as_str()).copied();
        let next = store::next_box(current, row.correct);
        mastered += u32::from(next == MAX_BOX);
        mastered -= u32::from(current == Some(MAX_BOX));
        boxes.insert(&row.item, next);
        match period.bucket_of(row.day) {
            Some(ix) => at_end[ix] = Some(mastered),
            None if row.day < period.from => before = mastered,
            None => {}
        }
    }
    let mut last = before;
    buckets
        .into_iter()
        .zip(at_end)
        .map(|(bucket, count)| {
            last = count.unwrap_or(last);
            (bucket, last)
        })
        .collect()
}

fn trouble(drill: Drill, attempts: &[&AttemptRow], states: &HashMap<String, store::ItemState>) -> Vec<Trouble> {
    let mut by_item: HashMap<&str, Trouble> = HashMap::new();
    for row in attempts {
        let entry = by_item.entry(&row.item).or_insert_with(|| Trouble {
            item: label(drill, &row.item),
            expected: expected(drill, &row.item),
            wrong: 0,
            accuracy: Tally::default(),
            leitner_box: states.get(&row.item).map(|state| state.leitner_box),
            last_wrong: String::new(),
        });
        if row.first_try {
            entry.accuracy.add(row.correct);
        }
        if !row.correct {
            entry.wrong += 1;
            entry.last_wrong = answer_label(drill, &row.item, &row.answer);
        }
    }
    let mut trouble: Vec<Trouble> = by_item.into_values().filter(|item| item.wrong > 0).collect();
    trouble.sort_by(|a, b| {
        b.wrong
            .cmp(&a.wrong)
            .then(a.accuracy.percent().partial_cmp(&b.accuracy.percent()).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.item.cmp(&b.item))
    });
    trouble.truncate(TROUBLE_ROWS);
    trouble
}

fn level_of(drill: Drill, item: &str) -> Option<Level> {
    let content = content::get();
    match drill {
        Drill::Articles => content.noun(item).map(|noun| noun.level),
        Drill::PrefixVerbs => content.prefix_verb(item).map(|verb| verb.level),
        Drill::IrregularVerbs => content.irregular_verb(item).map(|verb| verb.level),
        Drill::VocabularyEnDe | Drill::VocabularyDeEn => content.word(item).map(|word| word.level),
        Drill::LessonReview => content.review_item(item).map(|item| item.level(&content.units)),
        Drill::Cases => Question::of(item).map(|question| question.sentence.level),
    }
}

/// How an item is named in the trouble table: its key, or a review item's prompt.
fn label(drill: Drill, item: &str) -> String {
    let content = content::get();
    match drill {
        Drill::LessonReview => {
            content.review_item(item).map_or_else(|| item.to_string(), |item| review::prompt_text(item, &content.units))
        }
        Drill::Cases => Question::of(item)
            .map_or_else(|| item.to_string(), |question| format!("{} ({})", question.sentence.text, question.cue)),
        _ => item.to_string(),
    }
}

/// An answer as the trouble table shows it: a picked cell as its form and place, `dem · Dativ m`.
fn answer_label(drill: Drill, item: &str, answer: &str) -> String {
    match (drill, Question::of(item), Cell::parse(answer)) {
        (Drill::Cases, Some(question), Some(cell)) => cell_label(&question, cell),
        _ => answer.replace(" | ", ", "),
    }
}

/// `dem · Dativ m`.
fn cell_label(question: &Question, cell: Cell) -> String {
    let form = question.form_at(cell).unwrap_or_else(|| "–".to_string());
    format!("{form} · {} {}", cell.case.label(), cell.gender.short())
}

/// The right answer to show next to a trouble item.
fn expected(drill: Drill, item: &str) -> String {
    let content = content::get();
    match drill {
        Drill::Articles => content.noun(item).map(|noun| noun.article.as_str().to_string()),
        Drill::PrefixVerbs => content.prefix_verb(item).and_then(|verb| verb.meanings.first().cloned()),
        Drill::IrregularVerbs => content.irregular_verb(item).map(|verb| {
            let auxiliary = match verb.auxiliary {
                Auxiliary::Haben => "hat",
                Auxiliary::Sein => "ist",
                Auxiliary::Both => "hat/ist",
            };
            format!("{}, {auxiliary} {}", verb.praeteritum, verb.partizip2)
        }),
        Drill::VocabularyEnDe => content.word(item).map(|word| word.german()),
        Drill::VocabularyDeEn => content.word(item).and_then(|word| word.meanings.first().cloned()),
        Drill::LessonReview => content.review_item(item).map(|item| review::answer_text(item, &content.units)),
        Drill::Cases => Question::of(item).map(|question| cell_label(&question, question.expected())),
    }
    .unwrap_or_default()
}

/// Groups first-try answers by `key`, keeping only keys that at least
/// `min_items` content entries share, weakest first.
fn grouped<'a>(
    attempts: &[&AttemptRow],
    keys: impl Iterator<Item = (&'a str, String)>,
    min_items: usize,
    include: impl Fn(&AttemptRow) -> bool,
) -> Vec<Category> {
    let mut key_of: HashMap<&str, String> = HashMap::new();
    let mut items_per_key: HashMap<String, usize> = HashMap::new();
    for (item, key) in keys {
        *items_per_key.entry(key.clone()).or_default() += 1;
        key_of.insert(item, key);
    }
    let mut tallies: HashMap<&str, Tally> = HashMap::new();
    for row in attempts.iter().filter(|row| row.first_try && include(row)) {
        if let Some(key) = key_of.get(row.item.as_str()) {
            tallies.entry(key).or_default().add(row.correct);
        }
    }
    let mut categories: Vec<Category> = items_per_key
        .iter()
        .filter(|(_, items)| **items >= min_items)
        .map(|(key, _)| Category { label: key.clone(), tally: tallies.get(key.as_str()).copied().unwrap_or_default() })
        .collect();
    // A stable base order (by name) before sorting, so ties don't shuffle between renders.
    categories.sort_by(|a, b| a.label.cmp(&b.label));
    weakest_first(&mut categories);
    categories
}

fn articles(attempts: &[&AttemptRow]) -> Detail {
    let content = content::get();
    let mut confusion = [[0; 3]; 3];
    let mut by_article: Vec<Category> = ARTICLES.iter().map(|article| Category::new(article.as_str())).collect();
    for row in attempts.iter().filter(|row| row.first_try) {
        let Some(noun) = content.noun(&row.item) else { continue };
        let expected = ARTICLES.iter().position(|a| *a == noun.article).expect("every article is listed");
        by_article[expected].tally.add(row.correct);
        if let Some(chosen) = ARTICLES.iter().position(|a| a.as_str() == row.answer) {
            confusion[expected][chosen] += 1;
        }
    }
    let rules = content
        .nouns
        .iter()
        .map(|noun| (noun.word.as_str(), noun.rule.clone().unwrap_or_else(|| "no rule".to_string())));
    let by_rule = grouped(attempts, rules, MIN_GROUP_ITEMS, |row| !row.hinted);
    Detail::Articles { confusion, by_article, by_rule }
}

fn prefix_verbs(attempts: &[&AttemptRow]) -> Detail {
    let content = content::get();
    let prefixes = content.prefix_verbs.iter().map(|verb| (verb.verb.as_str(), format!("{}-", verb.prefix)));
    let by_prefix = grouped(attempts, prefixes, MIN_PREFIX_VERBS, |_| true);

    let (mut separable, mut inseparable) = (Tally::default(), Tally::default());
    for row in attempts.iter().filter(|row| row.first_try) {
        match content.prefix_verb(&row.item) {
            Some(verb) if verb.separable => separable.add(row.correct),
            Some(_) => inseparable.add(row.correct),
            None => {}
        }
    }

    let bases = content.prefix_verbs.iter().map(|verb| (verb.verb.as_str(), verb.base.clone()));
    let mut verbs_per_base: HashMap<&str, u32> = HashMap::new();
    for verb in &content.prefix_verbs {
        *verbs_per_base.entry(&verb.base).or_default() += 1;
    }
    let families = grouped(attempts, bases, MIN_GROUP_ITEMS, |_| true)
        .into_iter()
        .map(|category| Family {
            verbs: verbs_per_base.get(category.label.as_str()).copied().unwrap_or_default(),
            base: category.label,
            tally: category.tally,
        })
        .collect();
    Detail::PrefixVerbs { by_prefix, separable, inseparable, families }
}

fn vocabulary(attempts: &[&AttemptRow]) -> Detail {
    let content = content::get();
    let mut by_part: Vec<Category> = PartOfSpeech::ALL.iter().map(|part| Category::new(part.label())).collect();
    for row in attempts.iter().filter(|row| row.first_try) {
        if let Some(word) = content.word(&row.item) {
            let ix = PartOfSpeech::ALL.iter().position(|p| *p == word.part).expect("every part is listed");
            by_part[ix].tally.add(row.correct);
        }
    }

    // A word's first topic; words without one aren't grouped.
    let topics = content.vocabulary.iter().filter_map(|word| {
        let topic = word.topics.first()?;
        let (_, label, _) = content::TOPICS.iter().find(|(id, ..)| id == topic)?;
        Some((word.key.as_str(), label.to_string()))
    });
    let by_topic = grouped(attempts, topics, MIN_GROUP_ITEMS, |_| true);
    Detail::Vocabulary { by_part, by_topic }
}

fn lesson_review(attempts: &[&AttemptRow]) -> Detail {
    let content = content::get();
    let units = &content.units;
    let kinds = content.review.iter().map(|item| (item.key.as_str(), item.kind(units).name().to_string()));
    // Every type has items, so every type gets a bar.
    let by_kind = grouped(attempts, kinds, 1, |_| true);

    let unit_names = content
        .review
        .iter()
        .map(|item| (item.key.as_str(), item.unit(units).title.split(" (").next().unwrap_or_default().to_string()));
    let by_unit =
        grouped(attempts, unit_names, 1, |_| true).into_iter().filter(|category| category.tally.answers > 0).collect();
    Detail::LessonReview { by_kind, by_unit }
}

fn cases(attempts: &[&AttemptRow]) -> Detail {
    let content = content::get();
    let mut grid = [[Tally::default(); 4]; 4];
    let mut confusion = [[0; 4]; 4];
    let mut slips = Tally::default();
    for row in attempts {
        let Some(question) = Question::of(&row.item) else { continue };
        let expected = question.expected();
        let picked = Cell::parse(&row.answer);
        if !row.correct {
            slips.add(picked.is_some_and(|picked| matches!(question.judge(picked), Judgement::Slip { .. })));
        }
        if !row.first_try {
            continue;
        }
        if !row.hinted {
            grid[expected.case as usize][expected.gender as usize].add(row.correct);
        }
        if let Some(picked) = picked {
            confusion[expected.case as usize][picked.case as usize] += 1;
        }
    }
    let triggers = content.case_items.iter().map(|item| {
        let trigger = content.case_sentences[item.sentence].trigger;
        let label = content_cases::TRIGGER_GROUPS.iter().find(|(id, _)| *id == trigger.group()).map_or("", |(_, l)| l);
        (item.key.as_str(), label.to_string())
    });
    let by_trigger = grouped(attempts, triggers, 1, |_| true);
    Detail::Cases { grid: Box::new(grid), confusion: Box::new(confusion), by_trigger, slips }
}

/// The grid's rows and columns, for the views.
pub const CASE_ROWS: [Case; 4] = Case::ALL;
pub const CASE_COLUMNS: [Gender; 4] = Gender::ALL;

fn irregular_verbs(attempts: &[&AttemptRow]) -> Detail {
    let content = content::get();
    let mut parts = vec![Category::new("Präteritum"), Category::new("Partizip II"), Category::new("Auxiliary")];
    for parts_row in attempts.iter().filter(|row| row.first_try).filter_map(|row| row.parts) {
        parts[0].tally.add(parts_row.praeteritum);
        parts[1].tally.add(parts_row.partizip2);
        if let Some(auxiliary) = parts_row.auxiliary {
            parts[2].tally.add(auxiliary);
        }
    }

    let kinds = [VerbKind::Strong, VerbKind::Mixed, VerbKind::Modal, VerbKind::Irregular];
    let kind_label = |kind: VerbKind| match kind {
        VerbKind::Strong => "Strong",
        VerbKind::Mixed => "Mixed",
        VerbKind::Modal => "Modal",
        VerbKind::Irregular => "Irregular",
    };
    let mut by_kind: Vec<Category> = kinds.iter().map(|kind| Category::new(kind_label(*kind))).collect();
    for row in attempts.iter().filter(|row| row.first_try) {
        if let Some(verb) = content.irregular_verb(&row.item) {
            let ix = kinds.iter().position(|k| *k == verb.kind).expect("every kind is listed");
            by_kind[ix].tally.add(row.correct);
        }
    }

    let patterns =
        content.irregular_verbs.iter().filter_map(|verb| Some((verb.infinitive.as_str(), verb.ablaut.clone()?)));
    let by_ablaut = grouped(attempts, patterns, MIN_GROUP_ITEMS, |_| true);
    Detail::IrregularVerbs { parts, by_kind, by_ablaut }
}

#[cfg(test)]
#[path = "drill_tests.rs"]
mod tests;
