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
