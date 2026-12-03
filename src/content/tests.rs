#[test]
fn content_parses() {
    let content = super::get();
    assert!(!content.nouns.is_empty());
    assert!(!content.prefix_verbs.is_empty());
    assert!(!content.irregular_verbs.is_empty());
}

#[test]
fn rules_and_ablaut_are_complete() {
    let content = super::get();
    for noun in &content.nouns {
        assert_eq!(noun.hint.is_some(), noun.rule.is_some(), "{}: a hint needs a rule and vice versa", noun.word);
    }
    for verb in &content.irregular_verbs {
        let strong = verb.kind == super::VerbKind::Strong;
        assert_eq!(strong, verb.ablaut.is_some(), "{}: strong verbs, and only they, have an ablaut", verb.infinitive);
    }
}

#[test]
fn noun_topics_are_listed() {
    for noun in &super::get().nouns {
        assert!(super::TOPICS.iter().any(|(id, ..)| *id == noun.topic), "{}: unknown topic {}", noun.word, noun.topic);
    }
}

#[test]
fn vocabulary_agrees_with_nouns() {
    let content = super::get();
    assert!(content.vocabulary.len() > 1000);
    let mut problems = Vec::new();
    for word in content.vocabulary.iter().filter(|word| !word.articles.is_empty()) {
        let Some(noun) = content.noun(&word.key) else { continue };
        if !word.articles.contains(&noun.article) {
            problems.push(format!(
                "{}: {:?} in the lessons, {} in nouns.toml",
                word.key,
                word.articles,
                noun.article.as_str()
            ));
        }
        if let (Some(lesson), Some(toml)) = (&word.plural, &noun.plural)
            && lesson != toml
        {
            problems.push(format!("{}: plural {lesson} in the lessons, {toml} in nouns.toml", word.key));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn chat_topics_are_consistent() {
    let content = super::get();
    assert!(!content.topics.is_empty() && !content.scenarios.is_empty());

    let keys = content.topics.iter().map(|topic| &topic.key).chain(content.scenarios.iter().map(|s| &s.key));
    let mut seen = std::collections::HashSet::new();
    for key in keys {
        assert!(seen.insert(key), "duplicate chat topic key {key}");
    }

    let lessons: Vec<&str> =
        content.units.iter().flat_map(|unit| &unit.lessons).map(|lesson| lesson.id.as_str()).collect();
    let links = content
        .topics
        .iter()
        .filter_map(|t| t.lesson.as_ref())
        .chain(content.scenarios.iter().filter_map(|s| s.lesson.as_ref()));
    for lesson in links {
        assert!(lessons.contains(&lesson.as_str()), "unknown lesson {lesson}");
    }
}
