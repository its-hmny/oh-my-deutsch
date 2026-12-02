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
    /// Items up to and including this level; `B2` means all levels.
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
        let mut parts = vec![level_label(self.max_level).to_string()];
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

/// "A1 only", "Up to A2", …, "All levels": the label of a maximum level.
pub fn level_label(level: Level) -> &'static str {
    match level {
        Level::A1 => "A1 only",
        Level::A2 => "Up to A2",
        Level::B1 => "Up to B1",
        Level::B2 => "All levels",
    }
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
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        let item = |key: &str, level, topic| CatalogItem { key: key.into(), level, facets: vec![("topic", topic)] };
        Catalog {
            items: vec![
                item("Brot", Level::A1, "food"),
                item("Tisch", Level::A1, "home"),
                item("Gericht", Level::A2, "food"),
                item("Ernte", Level::B1, "food"),
            ],
            facets: vec![Facet {
                id: "topic",
                label: "Topic",
                options: vec![FacetOption { id: "food", label: "food" }, FacetOption { id: "home", label: "home" }],
                multiple: true,
            }],
        }
    }

    #[test]
    fn filters_by_level_and_facet() {
        let catalog = catalog();
        let mut setup = Setup::new(Level::A2);
        assert_eq!(setup.keys(&catalog), ["Brot", "Tisch", "Gericht"]);

        let topic = &catalog.facets[0];
        setup.choose(topic, Some("food"));
        assert_eq!(setup.keys(&catalog), ["Brot", "Gericht"]);
        assert_eq!(setup.describe(&catalog), "Up to A2 · food · 20 per session");
        setup.choose(topic, Some("home"));
        assert_eq!(setup.keys(&catalog).len(), 3);
        setup.choose(topic, Some("food"));
        setup.choose(topic, Some("home"));
        assert!(setup.choices.is_empty(), "unselecting the last option selects all");
        setup.choose(topic, Some("home"));
        setup.choose(topic, None);
        assert!(setup.choices.is_empty());

        setup.max_level = Level::B2;
        assert_eq!(setup.keys(&catalog).len(), 4);
    }

    #[test]
    fn single_choice_facet() {
        let facet = Facet {
            id: "kind",
            label: "Kind",
            options: vec![FacetOption { id: "a", label: "A" }, FacetOption { id: "b", label: "B" }],
            multiple: false,
        };
        let mut setup = Setup::new(Level::B2);
        setup.choose(&facet, Some("a"));
        setup.choose(&facet, Some("b"));
        assert_eq!(setup.selected("kind"), ["b"]);
    }

    #[test]
    fn saved_setups_round_trip_and_are_sanitised() {
        let mut store = Store::open_in_memory().unwrap();
        let catalog = catalog();
        assert_eq!(load(&store, Drill::Articles, &catalog), Setup::new(Level::A1));

        let mut setup = Setup::new(Level::B1);
        setup.length = 40;
        setup.choose(&catalog.facets[0], Some("home"));
        save(&mut store, Drill::Articles, &setup).unwrap();
        assert_eq!(load(&store, Drill::Articles, &catalog), setup);

        let stale = r#"{"max_level":"A2","length":7,"choices":{"topic":["home","gone"],"old":["x"]}}"#;
        store.set_drill_setup(Drill::Articles, stale).unwrap();
        let loaded = load(&store, Drill::Articles, &catalog);
        assert_eq!((loaded.length, loaded.selected("topic")), (DEFAULT_LENGTH, &["home".to_string()][..]));
        assert_eq!(loaded.choices.len(), 1);

        store.set_drill_setup(Drill::Articles, "not json").unwrap();
        assert_eq!(load(&store, Drill::Articles, &catalog), Setup::new(Level::A1));
    }

    #[test]
    fn default_level_follows_lessons() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(lesson_level(&store), Level::A1);
        let a2 = content::get()
            .units
            .iter()
            .flat_map(|unit| &unit.lessons)
            .find(|lesson| lesson.level == Level::A2)
            .expect("an A2 lesson");
        store.record_lesson_run(&a2.id, 0, &[]).unwrap();
        assert_eq!(lesson_level(&store), Level::A2);
    }

    #[test]
    fn counts_a_selection() {
        let mut store = Store::open_in_memory().unwrap();
        let d = Drill::Articles;
        store.record(d, "Brot", false, "der").unwrap(); // due now
        store.record(d, "Tisch", true, "der").unwrap(); // due tomorrow
        store.record(d, "Ernte", false, "der").unwrap(); // outside the selection
        let keys = ["Brot", "Tisch", "Gericht"].map(String::from);
        let counts = counts(&store, d, &keys).unwrap();
        assert_eq!(counts, Counts { items: 3, seen: 2, mastered: 0, due: 1 });
    }
}
