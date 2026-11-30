//! Rendering the Tutor's feedback: underlined learner text, verdict lines and
//! issue cards. Plain functions over [`Feedback`], so the voice feature can
//! show the same feedback next to its transcript.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, tag::Tag, tooltip::Tooltip, v_flex};
use gpui_kit::*;

use crate::chat::{Category, Feedback, Issue, Severity, Verdict, feedback};
use crate::content;
use crate::practice::Drill;
use crate::ui::kit;

/// Feedback plus where each issue sits in the learner's text.
pub struct Located {
    pub feedback: Feedback,
    /// Byte ranges per issue, from [`feedback::locate`].
    pub spans: Vec<Vec<Range<usize>>>,
}

impl Located {
    pub fn new(text: &str, feedback: Feedback) -> Self {
        let spans = feedback::locate(text, &feedback.issues);
        Self { feedback, spans }
    }
}

fn severity_color(severity: Severity, cx: &App) -> Hsla {
    match severity {
        Severity::Error => cx.theme().danger,
        Severity::Suggestion => cx.theme().warning,
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Icon, colour and title summing up the feedback, e.g. "2 errors · 1 suggestion".
pub fn verdict(feedback: &Feedback, cx: &App) -> (IconName, Hsla, String) {
    let errors = feedback.error_count();
    let suggestions = feedback.issues.len() - errors;
    match feedback.verdict() {
        Verdict::Perfect => (IconName::CircleCheck, cx.theme().success, "Perfekt!".to_string()),
        Verdict::Suggestions => (IconName::Info, cx.theme().warning, plural(suggestions, "suggestion", "suggestions")),
        Verdict::Errors => {
            let mut title = plural(errors, "error", "errors");
            if suggestions > 0 {
                title = format!("{title} · {}", plural(suggestions, "suggestion", "suggestions"));
            }
            (IconName::CircleX, cx.theme().danger, title)
        }
    }
}

pub fn category_label(category: Category, english: bool) -> &'static str {
    if english { category.label_en() } else { category.label() }
}

pub fn explanation(issue: &Issue, english: bool) -> &str {
    if english { &issue.explanation_en } else { &issue.explanation_de }
}

/// The learner's message with a wavy underline under each located issue, and
/// the issue as a tooltip on hover.
pub fn learner_text(
    id: impl Into<ElementId>,
    text: &str,
    located: Option<&Located>,
    english: bool,
    cx: &App,
) -> AnyElement {
    let Some(located) = located else { return div().child(text.to_string()).into_any_element() };

    let mut marks: Vec<(Range<usize>, Issue)> = located
        .spans
        .iter()
        .zip(&located.feedback.issues)
        .flat_map(|(ranges, issue)| ranges.iter().map(|range| (range.clone(), issue.clone())))
        .collect();
    marks.sort_by_key(|(range, _)| range.start);

    let highlights: Vec<(Range<usize>, HighlightStyle)> = marks
        .iter()
        .map(|(range, issue)| {
            let underline =
                UnderlineStyle { thickness: px(1.5), color: Some(severity_color(issue.severity, cx)), wavy: true };
            (range.clone(), HighlightStyle { underline: Some(underline), ..Default::default() })
        })
        .collect();

    let marks = Rc::new(marks);
    InteractiveText::new(id, StyledText::new(text.to_string()).with_highlights(highlights))
        .tooltip(move |index, window, cx| {
            let (_, issue) = marks.iter().find(|(range, _)| range.contains(&index))?;
            let issue = issue.clone();
            Some(Tooltip::element(move |_, cx| issue_summary(&issue, english, cx)).build(window, cx))
        })
        .into_any_element()
}

/// `original → suggestion`, coloured by severity.
fn correction_line(issue: &Issue, cx: &App) -> Div {
    h_flex()
        .gap_2()
        .flex_wrap()
        .child(div().text_color(cx.theme().muted_foreground).line_through().child(issue.original.clone()))
        .child("→")
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(severity_color(issue.severity, cx))
                .child(issue.suggestion.clone()),
        )
}

fn category_tag(issue: &Issue, english: bool) -> Tag {
    let tag = match issue.severity {
        Severity::Error => Tag::danger(),
        Severity::Suggestion => Tag::warning(),
    };
    tag.small().child(category_label(issue.category, english))
}

/// The hover card on an underline.
fn issue_summary(issue: &Issue, english: bool, cx: &App) -> Div {
    v_flex()
        .gap_1()
        .max_w(px(280.))
        .child(h_flex().gap_3().justify_between().child(correction_line(issue, cx)).child(category_tag(issue, english)))
        .child(div().text_sm().child(explanation(issue, english).to_string()))
}

/// The card for one issue in the Feedback panel. `practise` is the "Practise in drill" button, if any.
pub fn issue_card(issue: &Issue, english: bool, practise: Option<AnyElement>, cx: &App) -> Div {
    kit::details(cx)
        .gap_2()
        .p_3()
        .child(h_flex().gap_3().justify_between().child(correction_line(issue, cx)).child(category_tag(issue, english)))
        .child(div().text_sm().child(explanation(issue, english).to_string()))
        .children(practise.map(|button| h_flex().justify_end().child(button)))
}

/// The drill item this issue is about, for "Practise in drill": article, gender
/// and plural issues on a noun of the Articles drill, verb-form and auxiliary
/// issues on a verb of the Irregular verbs drill.
pub fn drill_link(issue: &Issue) -> Option<(Drill, String)> {
    let lemma = issue.lemma.as_deref()?.trim();
    let content = content::get();
    match issue.category {
        Category::Article | Category::Gender | Category::Plural => {
            let noun = content.noun(lemma).or_else(|| content.noun(&capitalise(lemma)))?;
            Some((Drill::Articles, noun.word.clone()))
        }
        Category::VerbForm | Category::Auxiliary => {
            let verb = content.irregular_verb(&lemma.to_lowercase())?;
            Some((Drill::IrregularVerbs, verb.infinitive.clone()))
        }
        _ => None,
    }
}

fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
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
}
