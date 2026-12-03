// Not `super::*`: that would bring in `gpui_kit::test` in place of the std `#[test]`.
use super::{Category, Drill, Issue, Severity, content, drill_link};

fn issue(category: Category, lemma: &str) -> Issue {
    Issue {
        original: String::new(),
        suggestion: String::new(),
        category,
        severity: Severity::Error,
        explanation_de: String::new(),
        explanation_en: String::new(),
        lemma: Some(lemma.into()),
    }
}

#[test]
fn links_issues_to_drill_items() {
    let noun = &content::get().nouns[0].word;
    assert_eq!(drill_link(&issue(Category::Article, &noun.to_lowercase())), Some((Drill::Articles, noun.clone())));
    assert_eq!(drill_link(&issue(Category::Auxiliary, "gehen")), Some((Drill::IrregularVerbs, "gehen".into())));
    assert_eq!(drill_link(&issue(Category::Case, "gehen")), None);
    assert_eq!(drill_link(&issue(Category::Article, "Nichtswort")), None);
}
