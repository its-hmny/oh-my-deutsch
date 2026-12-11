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

/// The catalog of helpers/parity/setup.json. Its ids live for the whole test run.
fn parity_catalog(value: &serde_json::Value) -> Catalog {
    let leak = |value: &serde_json::Value| -> &'static str { value.as_str().unwrap().to_string().leak() };
    let items = value["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| CatalogItem {
            key: item["key"].as_str().unwrap().to_string(),
            level: Level::parse(item["level"].as_str().unwrap()).unwrap(),
            facets: item["facets"].as_array().unwrap().iter().map(|pair| (leak(&pair[0]), leak(&pair[1]))).collect(),
        })
        .collect();
    let facets = value["facets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|facet| Facet {
            id: leak(&facet["id"]),
            label: leak(&facet["label"]),
            options: facet["options"]
                .as_array()
                .unwrap()
                .iter()
                .map(|option| FacetOption { id: leak(&option["id"]), label: leak(&option["label"]) })
                .collect(),
            multiple: facet["multiple"].as_bool().unwrap(),
        })
        .collect();
    Catalog { items, facets }
}

/// The cases in helpers/parity/setup.json, which the mobile app's port (mobile/lib/practice/setup.ts) runs too.
#[test]
fn parity_cases() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../../helpers/parity/setup.json")).unwrap();
    let catalog = parity_catalog(&cases["catalog"]);
    let setup_of = |value: &serde_json::Value| serde_json::from_value::<Setup>(value.clone()).unwrap();
    let mut failures = Vec::new();

    for case in cases["keys"].as_array().unwrap() {
        let setup = setup_of(&case["setup"]);
        let expected: Vec<&str> = case["keys"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
        if setup.keys(&catalog) != expected || setup.describe(&catalog) != case["describe"].as_str().unwrap() {
            failures.push(format!("keys: {case}: got {:?}, {:?}", setup.keys(&catalog), setup.describe(&catalog)));
        }
    }

    for case in cases["choose"].as_array().unwrap() {
        let mut setup = Setup::new(Level::B2);
        for step in case["steps"].as_array().unwrap() {
            let facet = catalog.facets.iter().find(|facet| facet.id == step["facet"].as_str().unwrap()).unwrap();
            setup.choose(facet, step["option"].as_str());
            let expected: BTreeMap<String, Vec<String>> = serde_json::from_value(step["choices"].clone()).unwrap();
            if setup.choices != expected {
                failures.push(format!("choose: {}: after {step}, got {:?}", case["name"], setup.choices));
            }
        }
    }

    for case in cases["load"].as_array().unwrap() {
        let mut store = Store::open_in_memory().unwrap();
        if let Some(saved) = case["saved"].as_str() {
            store.set_drill_setup(Drill::Articles, saved).unwrap();
        }
        let loaded = load(&store, Drill::Articles, &catalog);
        if loaded != setup_of(&case["setup"]) {
            failures.push(format!("load: {case}: got {loaded:?}"));
        }
    }

    for case in cases["save"].as_array().unwrap() {
        let mut store = Store::open_in_memory().unwrap();
        save(&mut store, Drill::Articles, &setup_of(&case["setup"])).unwrap();
        let saved = store.drill_setup(Drill::Articles).unwrap().unwrap();
        if saved != case["json"].as_str().unwrap() {
            failures.push(format!("save: {case}: got {saved}"));
        }
    }

    for case in cases["counts"].as_array().unwrap() {
        let mut store = Store::open_in_memory().unwrap();
        for answer in case["answers"].as_array().unwrap() {
            let attempt =
                store::Attempt { correct: answer["correct"].as_bool().unwrap(), answer: "", ..Default::default() };
            let (item, at) = (answer["item"].as_str().unwrap(), answer["at"].as_i64().unwrap());
            store.record_attempt_at(Drill::Articles, item, &attempt, at).unwrap();
        }
        store.set_clock(case["now"].as_i64().unwrap());
        let keys: Vec<String> =
            case["keys"].as_array().unwrap().iter().map(|key| key.as_str().unwrap().to_string()).collect();
        let got = counts(&store, Drill::Articles, &keys).unwrap();
        let expected = &case["counts"];
        let expected = Counts {
            items: expected["items"].as_u64().unwrap() as usize,
            seen: expected["seen"].as_u64().unwrap() as usize,
            mastered: expected["mastered"].as_u64().unwrap() as usize,
            due: expected["due"].as_u64().unwrap() as usize,
        };
        if got != expected {
            failures.push(format!("counts: {}: got {got:?}", case["name"]));
        }
    }
    assert!(failures.is_empty(), "parity cases failed:\n{}", failures.join("\n"));
}
