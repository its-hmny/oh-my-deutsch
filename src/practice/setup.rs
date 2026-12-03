//! A drill's setup: which items a session draws from, and how many.
//!
//! Each drill declares its items as a [`Catalog`], with a level and a value per
//! [`Facet`] (e.g. a noun's topic). The learner's choice is a [`Setup`]: a
//! maximum level, a session length and the selected options of each facet.
//! The setup screen renders any catalog, so a new drill only declares one.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::Drill;
use crate::content::{self, Level};
use crate::store::{self, MAX_BOX, Store};

/// Session lengths to choose from.
pub const LENGTHS: [usize; 3] = [10, 20, 40];

/// The session length until the learner picks another.
pub const DEFAULT_LENGTH: usize = 20;

/// One filter a drill offers, e.g. the nouns' topic.
pub struct Facet {
    /// Stable id, persisted in [`Setup::choices`].
    pub id: &'static str,
    pub label: &'static str,
    pub options: Vec<FacetOption>,
    /// Any number of options (toggle chips) rather than one of them (a choice with "All" first).
    pub multiple: bool,
}

pub struct FacetOption {
    /// Stable id, persisted in [`Setup::choices`].
    pub id: &'static str,
    pub label: &'static str,
}

/// A drill item as the setup sees it.
pub struct CatalogItem {
    pub key: String,
    pub level: Level,
    /// The item's option id for each facet it has a value for, as `(facet id, option id)`.
    pub facets: Vec<(&'static str, &'static str)>,
}

/// Everything a drill can be set up with: its items and its facets.
pub struct Catalog {
    pub items: Vec<CatalogItem>,
    pub facets: Vec<Facet>,
}

/// The learner's choice for one drill.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    /// Items up to and including this level; `B2` is every item.
    pub max_level: Level,
    pub length: usize,
    /// Selected option ids by facet id. A facet that's missing or empty matches everything.
    #[serde(default)]
    pub choices: BTreeMap<String, Vec<String>>,
}

impl Setup {
    pub fn new(max_level: Level) -> Self {
        Self { max_level, length: DEFAULT_LENGTH, choices: BTreeMap::new() }
    }

    /// The selected option ids of `facet`; empty means all.
    pub fn selected(&self, facet: &str) -> &[String] {
        self.choices.get(facet).map_or(&[], Vec::as_slice)
    }

    /// Selects `option` of `facet`, or unselects it if it's a selected option of a `multiple` facet.
    /// `None` selects all.
    pub fn choose(&mut self, facet: &Facet, option: Option<&str>) {
        let Some(option) = option else {
            self.choices.remove(facet.id);
            return;
        };
        let selected = self.choices.entry(facet.id.to_string()).or_default();
        if !facet.multiple {
            *selected = vec![option.to_string()];
        } else if let Some(ix) = selected.iter().position(|id| id == option) {
            selected.remove(ix);
        } else {
            selected.push(option.to_string());
        }
        if selected.is_empty() {
            self.choices.remove(facet.id);
        }
    }

    pub fn matches(&self, item: &CatalogItem) -> bool {
        item.level <= self.max_level
            && self.choices.iter().all(|(facet, selected)| {
                selected.is_empty()
                    || item.facets.iter().any(|(id, value)| id == facet && selected.iter().any(|s| s == value))
            })
    }

    /// Keys of the items in `catalog` that match, in catalog order.
    pub fn keys(&self, catalog: &Catalog) -> Vec<String> {
        catalog.items.iter().filter(|item| self.matches(item)).map(|item| item.key.clone()).collect()
    }

    /// One line for the drill list, e.g. "Up to A2 · food, home · 20 per session".
    pub fn describe(&self, catalog: &Catalog) -> String {
        let mut parts = vec![level_label(self.max_level)];
        for facet in &catalog.facets {
            let selected: Vec<&str> = facet
                .options
                .iter()
                .filter(|option| self.selected(facet.id).iter().any(|id| id == option.id))
                .map(|option| option.label)
                .collect();
            if !selected.is_empty() {
                parts.push(selected.join(", "));
            }
        }
        parts.push(format!("{} per session", self.length));
        parts.join(" · ")
    }

    /// Drops what `catalog` no longer offers, e.g. a removed topic, and snaps the length to one of [`LENGTHS`].
    fn sanitize(mut self, catalog: &Catalog) -> Self {
        self.choices.retain(|facet_id, selected| {
            let Some(facet) = catalog.facets.iter().find(|facet| facet.id == facet_id) else { return false };
            selected.retain(|id| facet.options.iter().any(|option| option.id == id));
            if !facet.multiple {
                selected.truncate(1);
            }
            !selected.is_empty()
        });
        if !LENGTHS.contains(&self.length) {
            self.length = DEFAULT_LENGTH;
        }
        self
    }
}

/// "Up to A2": the label of a maximum level.
pub fn level_label(level: Level) -> String {
    format!("Up to {}", level.as_str())
}

/// The level of the lessons the learner has got to: the highest level among the lessons
/// with at least one run, or A1.
pub fn lesson_level(store: &Store) -> Level {
    let progress = store.lesson_progress().unwrap_or_default();
    content::get()
        .units
        .iter()
        .flat_map(|unit| &unit.lessons)
        .filter(|lesson| progress.contains_key(&lesson.id))
        .map(|lesson| lesson.level)
        .max()
        .unwrap_or(Level::A1)
}

/// The setup `drill` last started with, or the default: up to the lessons' level, everything else open.
pub fn load(store: &Store, drill: Drill, catalog: &Catalog) -> Setup {
    let saved = store.drill_setup(drill).ok().flatten();
    match saved.and_then(|json| serde_json::from_str::<Setup>(&json).ok()) {
        Some(setup) => setup.sanitize(catalog),
        None => Setup::new(lesson_level(store)),
    }
}

pub fn save(store: &mut Store, drill: Drill, setup: &Setup) -> store::Result<()> {
    let json = serde_json::to_string(setup).expect("a setup always serialises");
    store.set_drill_setup(drill, &json)
}

/// Progress numbers over a selection of a drill's items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub items: usize,
    pub seen: usize,
    pub mastered: usize,
    pub due: usize,
}

/// Counts `keys` that have been seen, are mastered and are due.
pub fn counts(store: &Store, drill: Drill, keys: &[String]) -> store::Result<Counts> {
    let states: HashMap<String, store::ItemState> = store.item_states(drill)?.into_iter().collect();
    let now = store.now();
    let mut counts = Counts { items: keys.len(), ..Counts::default() };
    for state in keys.iter().filter_map(|key| states.get(key)) {
        counts.seen += 1;
        counts.mastered += usize::from(state.leitner_box == MAX_BOX);
        counts.due += usize::from(state.due_at <= now);
    }
    Ok(counts)
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
