//! A drill's tab: summary, Leitner boxes, mastery over time, accuracy by
//! category, trouble items, and the drill's own breakdowns.

use std::collections::HashMap;

use super::{Bucket, Category, Period, Range, Tally, weakest_first};
use crate::content::vocabulary::PartOfSpeech;
use crate::content::{self, Article, Auxiliary, Level, VerbKind};
use crate::practice::Drill;
use crate::store::{self, AttemptRow, MAX_BOX, Result, Store};

/// The trouble-items table shows at most this many rows.
const TROUBLE_ROWS: usize = 20;
/// Prefixes, gender rules and ablaut patterns get a bar when this many items share them.
const MIN_GROUP_ITEMS: usize = 3;
/// Prefixes get a bar when this many verbs share them.
const MIN_PREFIX_VERBS: usize = 5;

const LEVELS: [Level; 4] = [Level::A1, Level::A2, Level::B1, Level::B2];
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
            item: row.item.clone(),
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
            entry.last_wrong = row.answer.replace(" | ", ", ");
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
    }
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
mod tests {
    use super::*;
    use crate::store::{Attempt, Parts};

    fn record(store: &mut Store, drill: Drill, item: &str, correct: bool, answer: &str) {
        store.record(drill, item, correct, answer).unwrap();
    }

    #[test]
    fn articles_report() {
        let mut store = Store::open_in_memory().unwrap();
        record(&mut store, Drill::Articles, "Zeitung", false, "der");
        record(&mut store, Drill::Articles, "Zeitung", false, "das");
        record(&mut store, Drill::Articles, "Tisch", true, "der");

        let report = report(&store, Drill::Articles, Range::Month).unwrap();
        assert_eq!((report.seen, report.accuracy), (2, Tally { answers: 3, correct: 1 }));
        assert_eq!(report.boxes[0], 1); // Zeitung
        assert_eq!(report.boxes[1], 1); // Tisch

        let Detail::Articles { confusion, by_rule, .. } = &report.detail else { panic!("articles detail") };
        assert_eq!(confusion[1], [1, 0, 1]); // die → der once, das once
        assert_eq!(confusion[0][0], 1);
        let ung = by_rule.iter().find(|c| c.label == "-ung").expect("-ung has a bar");
        assert_eq!(ung.tally, Tally { answers: 2, correct: 0 });

        let top = &report.trouble[0];
        assert_eq!((top.item.as_str(), top.expected.as_str(), top.wrong), ("Zeitung", "die", 2));
        assert_eq!(top.last_wrong, "das");
    }

    #[test]
    fn mastery_replays_the_leitner_rules() {
        let mut store = Store::open_in_memory().unwrap();
        for _ in 0..4 {
            record(&mut store, Drill::Articles, "Tisch", true, "der");
        }
        let report = report(&store, Drill::Articles, Range::Week).unwrap();
        assert_eq!(report.mastered, 1);
        assert_eq!(report.mastery.last().map(|(_, count)| *count), Some(1));
        assert_eq!(report.mastery.first().map(|(_, count)| *count), Some(0));
    }

    #[test]
    fn irregular_parts() {
        let mut store = Store::open_in_memory().unwrap();
        let parts = Parts { praeteritum: true, partizip2: false, auxiliary: Some(false) };
        let attempt = Attempt {
            correct: false,
            answer: "trank | ist getrunken",
            first_try: true,
            parts: Some(parts),
            ..Default::default()
        };
        store.record_attempt(Drill::IrregularVerbs, "trinken", &attempt).unwrap();

        let report = report(&store, Drill::IrregularVerbs, Range::All).unwrap();
        let Detail::IrregularVerbs { parts, by_ablaut, .. } = &report.detail else { panic!("irregular detail") };
        let tallies: Vec<_> = parts.iter().map(|c| (c.tally.answers, c.tally.correct)).collect();
        assert_eq!(tallies, [(1, 1), (1, 0), (1, 0)]);
        assert!(by_ablaut.iter().any(|c| c.label == "i–a–u" && c.tally.answers == 1));
        assert_eq!(report.trouble[0].expected, "trank, hat getrunken");
        assert_eq!(report.trouble[0].last_wrong, "trank, ist getrunken");
    }
}
