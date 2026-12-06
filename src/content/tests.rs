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
        // No plural (`–` in a lesson, no `plural` in nouns.toml) must match too.
        if !word.plural_only && word.plural != noun.plural {
            let show = |plural: &Option<String>| plural.clone().unwrap_or_else(|| "–".into());
            problems.push(format!(
                "{}: plural {} in the lessons, {} in nouns.toml",
                word.key,
                show(&word.plural),
                show(&noun.plural)
            ));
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

/// Words whose lessons teach different meanings on purpose: homographs and words with a
/// second sense taught later. Every other word gets the same meanings in every lesson.
const POLYSEMOUS: [(&str, &str); 28] = [
    ("sein", "to be; his"),
    ("ihr", "her; their"),
    ("zu", "too; closed; to"),
    ("als", "than; as; when"),
    ("am", "on (days); an + dem"),
    ("im", "in (months); in + dem"),
    ("nach", "past (times); to, after"),
    ("vor", "before (times); in front of"),
    ("bei", "at a company; at someone's place"),
    ("während", "while (conjunction); during (preposition)"),
    ("laut", "noisy; according to"),
    ("gleich", "soon; same"),
    ("sollte", "was supposed to (Präteritum); should (Konjunktiv II)"),
    ("weit", "loose (clothes); far"),
    ("offen", "open; outgoing (character)"),
    ("einfach", "single (ticket); simple"),
    ("sauer", "sour; annoyed"),
    ("stehen", "to stand; to suit"),
    ("passen", "to fit; to suit (a date)"),
    ("finden", "to find; to think (an opinion)"),
    ("spielen", "to play; to be set (a story)"),
    ("Rezept", "recipe; prescription"),
    ("Paar", "pair; couple"),
    ("Stunde", "hour; lesson"),
    ("Stelle", "place; job"),
    ("Glück", "luck; happiness"),
    ("getrennt", "separately (paying); separated (couple)"),
    ("Deutsche", "German man and German woman, one row per article"),
];

#[test]
fn a_word_has_the_same_meanings_in_every_lesson() {
    use std::collections::BTreeSet;
    let mut problems = Vec::new();
    for word in &super::get().vocabulary {
        if POLYSEMOUS.iter().any(|(key, _)| *key == word.key) {
            continue;
        }
        let meanings = |gloss: &String| super::vocabulary::parse_meanings(gloss).into_iter().collect::<BTreeSet<_>>();
        let first = meanings(&word.glosses[0]);
        if word.glosses[1..].iter().any(|gloss| meanings(gloss) != first) {
            problems.push(format!("{} ({}): {}", word.key, word.lessons.join(", "), word.glosses.join(" | ")));
        }
    }
    assert!(
        problems.is_empty(),
        "same word, different meanings; unify them or add to POLYSEMOUS:\n{}",
        problems.join("\n")
    );
}

#[test]
fn an_english_prompt_asks_for_one_word() {
    use std::collections::HashMap;
    let vocabulary = &super::get().vocabulary;
    let normalise = |gloss: &str| gloss.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut prompts: HashMap<String, Vec<&str>> = HashMap::new();
    for word in vocabulary {
        prompts.entry(normalise(&word.glosses[0])).or_default().push(&word.key);
    }
    let mut problems: Vec<String> = prompts
        .iter()
        .filter(|(_, keys)| keys.len() > 1)
        .map(|(prompt, keys)| format!("`{prompt}`: {}", keys.join(", ")))
        .collect();
    // Two prompts without context are also ambiguous when one has every meaning of the other,
    // e.g. `because` (*weil*) and `because, since` (*denn*). Context in one of them
    // (`cold (illness)`) tells them apart.
    let bare: Vec<_> = vocabulary.iter().filter(|word| !word.glosses[0].contains('(')).collect();
    for word in &bare {
        let asked = super::vocabulary::parse_meanings(&word.glosses[0]);
        for other in bare.iter().filter(|other| other.key != word.key) {
            let prompt = super::vocabulary::parse_meanings(&other.glosses[0]);
            if asked.iter().all(|meaning| prompt.contains(meaning)) {
                problems.push(format!("`{}` ({}) also fits {}", word.glosses[0], word.key, other.key));
            }
        }
    }
    problems.sort();
    assert!(problems.is_empty(), "add context in parentheses, e.g. `cold (illness)`:\n{}", problems.join("\n"));
}

#[test]
fn chat_links_suit_their_level() {
    let content = super::get();
    let links = content
        .topics
        .iter()
        .filter_map(|t| Some((&t.key, t.level, t.lesson.as_ref()?)))
        .chain(content.scenarios.iter().filter_map(|s| Some((&s.key, s.level, s.lesson.as_ref()?))));
    for (key, level, lesson) in links {
        let lesson = content.lesson(lesson).unwrap_or_else(|| panic!("{key}: unknown lesson {lesson}"));
        assert!(
            lesson.level <= level,
            "{key} is {} but links the {} lesson {}",
            level.as_str(),
            lesson.level.as_str(),
            lesson.id
        );
    }
}

#[test]
fn lessons_follow_the_layout() {
    use super::lessons::LessonKind;
    let mut problems = Vec::new();
    for lesson in super::get().units.iter().flat_map(|unit| &unit.lessons) {
        let headings: Vec<&str> = lesson.body.lines().filter_map(|line| line.strip_prefix("## ")).collect();
        let needs_words = lesson.kind != LessonKind::Grammar;
        let expected: &[&[&str]] = if needs_words {
            &[&["Explanation", "Beispiele", "Wortschatz"]]
        } else {
            &[&["Explanation", "Beispiele", "Wortschatz"], &["Explanation", "Beispiele"]]
        };
        if !expected.contains(&headings.as_slice()) {
            problems.push(format!("{}: sections {headings:?}", lesson.id));
        }
        if needs_words && lesson.topic.is_none() {
            problems.push(format!("{}: a {} lesson sets `topic`", lesson.id, lesson.kind.label().to_lowercase()));
        }
        for line in lesson.body.lines() {
            let label = line.strip_prefix("> **").and_then(|rest| rest.split_once(":**")).map(|(label, _)| label);
            if let Some(label) = label.filter(|label| label.chars().all(char::is_alphabetic))
                && !CALLOUTS.contains(&label)
            {
                problems.push(format!("{}: unknown callout `{label}`", lesson.id));
            }
        }
    }
    assert!(problems.is_empty(), "see content/lessons/README.md:\n{}", problems.join("\n"));
}

/// The `> **Label:**` boxes lessons may use.
const CALLOUTS: [&str; 2] = ["Tipp", "Merke"];

#[test]
fn cross_references_point_to_lessons() {
    let units = &super::get().units;
    let unit_number = |id: &str| id.split('-').next().unwrap_or_default().parse::<usize>().ok();
    let mut problems = Vec::new();
    for (unit_ix, unit) in units.iter().enumerate() {
        for lesson in &unit.lessons {
            let words: Vec<&str> = lesson.body.split_whitespace().collect();
            for (ix, pair) in words.windows(2).enumerate() {
                let number: String = pair[1].chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
                let Some(n) = number.trim_end_matches('-').split('-').next().and_then(|n| n.parse::<usize>().ok())
                else {
                    continue;
                };
                match pair[0].trim_start_matches(['(', '*']) {
                    "Unit" | "Einheit" => {
                        if !units.iter().any(|unit| unit_number(&unit.id) == Some(n)) {
                            problems.push(format!("{}: `{} {}` is no unit", lesson.id, pair[0], pair[1]));
                        }
                    }
                    "lesson" | "Lesson" | "Lektion" => {
                        // `lesson 3` is in this unit, `Unit 04, lesson 5` in that one, `lesson 09-06` explicit.
                        let mut target = unit_ix;
                        let mut index = n;
                        if let Some((u, l)) = number.split_once('-') {
                            target = units
                                .iter()
                                .position(|unit| unit_number(&unit.id) == u.parse().ok())
                                .unwrap_or(usize::MAX);
                            index = l.parse().unwrap_or(0);
                        } else if ix >= 2
                            && matches!(words[ix - 2].trim_start_matches('('), "Unit" | "Einheit")
                            && let Some(u) = words[ix - 1].strip_suffix(',')
                        {
                            let u = u.parse().ok();
                            target = units.iter().position(|unit| unit_number(&unit.id) == u).unwrap_or(usize::MAX);
                        }
                        let found = units.get(target).and_then(|unit| unit.lessons.get(index.wrapping_sub(1)));
                        match found {
                            None => problems.push(format!("{}: `{} {}` is no lesson", lesson.id, pair[0], pair[1])),
                            Some(found) if found.id == lesson.id => {
                                problems.push(format!("{}: `{} {}` is this lesson", lesson.id, pair[0], pair[1]))
                            }
                            Some(_) => {}
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A review aid, not a gate: the German words in each lesson's texts and exercises that no
/// Wortschatz up to that lesson teaches. Inflection and names make it noisy. Run it with
/// `cargo test untaught_words -- --ignored --nocapture`.
#[test]
#[ignore]
fn untaught_words() {
    use super::lessons::{ExerciseKind, Item};
    use std::collections::{BTreeSet, HashSet};

    const STOP: &str = "der die das den dem des ein eine einen einem einer eines ich du er sie es wir ihr \
        mich dich ihn uns euch mir dir ihm ihnen sich und oder aber nicht ja nein in im an am auf aus bei mit \
        nach von vor zu zum zur für um bin bist ist sind seid war waren hat habe hast haben hatte wird werden";
    let content = super::get();
    // Crude stemming, so *Kindern* finds *Kind* and *spielt* finds *spielen*.
    let stem = |word: &str| {
        let word = word.to_lowercase();
        let cut = ["ern", "en", "er", "es", "em", "st", "et", "te", "e", "n", "s", "t"]
            .iter()
            .find_map(|suffix| word.strip_suffix(suffix).filter(|rest| rest.chars().count() >= 3));
        cut.unwrap_or(&word).to_string()
    };
    let tokens = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphabetic()).filter(|t| t.chars().count() > 2).map(str::to_string).collect()
    };

    let mut known: HashSet<String> = STOP.split_whitespace().map(&stem).collect();
    for verb in &content.irregular_verbs {
        for form in [&verb.praeteritum, &verb.partizip2, &verb.present_3sg] {
            known.extend(tokens(form).iter().map(|t| stem(t)));
        }
    }
    let mut total = 0;
    for lesson in content.units.iter().flat_map(|unit| &unit.lessons) {
        for word in content.vocabulary.iter().filter(|word| word.lessons.contains(&lesson.id)) {
            let forms = word.forms().chain(word.plural.as_deref());
            known.extend(forms.flat_map(tokens).map(|t| stem(&t)));
        }
        let mut texts: Vec<&str> = Vec::new();
        for group in &lesson.exercises {
            texts.extend(group.text.as_deref());
            for item in &group.items {
                match item {
                    Item::Typed { prompt, accepted, .. } => {
                        if group.kind != ExerciseKind::Uebersetze {
                            texts.push(prompt);
                        }
                        texts.extend(accepted.iter().map(String::as_str));
                    }
                    Item::Choice { prompt, options, .. } => {
                        texts.push(prompt);
                        texts.extend(options.iter().map(String::as_str));
                    }
                    Item::TrueFalse { prompt, .. } => texts.push(prompt),
                    Item::Pair { left, .. } => texts.push(left),
                }
            }
        }
        let unknown: BTreeSet<String> =
            texts.iter().flat_map(|text| tokens(text)).filter(|t| !known.contains(&stem(t))).collect();
        if !unknown.is_empty() {
            total += unknown.len();
            println!("{} ({}): {}", lesson.id, unknown.len(), unknown.into_iter().collect::<Vec<_>>().join(", "));
        }
    }
    println!("{total} words in no earlier Wortschatz");
}
