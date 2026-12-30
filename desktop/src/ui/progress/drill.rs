//! A drill's tab: one template for all three drills, with each drill's own
//! breakdowns between the charts and the trouble items.

use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::*;

use super::widgets::{Column, accuracy_bars, columns, count_area, count_bars, empty, figures, percent, section, table};
use crate::stats::drill::{CASE_COLUMNS, CASE_ROWS, Detail, DrillReport};
use crate::stats::{MIN_ANSWERS, Tally};

pub fn render(report: &DrillReport, color: Hsla, cx: &App) -> Div {
    let head = figures(
        [
            ("Seen", format!("{} / {}", report.seen, report.total)),
            ("Mastered", report.mastered.to_string()),
            ("Due now", report.due.to_string()),
            ("Accuracy", percent(report.accuracy)),
        ],
        cx,
    );
    if report.seen == 0 {
        return v_flex()
            .gap_8()
            .child(head)
            .child(empty("No answers yet. Practise this drill to see your progress here.", cx));
    }

    let boxes = (1..).zip(report.boxes).map(|(n, count)| (SharedString::from(format!("Box {n}")), count)).collect();
    let unseen = report.total.saturating_sub(report.seen);
    let boxes = v_flex()
        .gap_2()
        .child(count_bars("boxes", boxes, color))
        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("{unseen} not seen yet")));

    let trouble_rows: Vec<Vec<String>> = report
        .trouble
        .iter()
        .map(|item| {
            vec![
                item.item.clone(),
                item.expected.clone(),
                item.wrong.to_string(),
                percent(item.accuracy),
                item.leitner_box.map_or_else(|| "–".to_string(), |b| b.to_string()),
                item.last_wrong.clone(),
            ]
        })
        .collect();
    let trouble = if trouble_rows.is_empty() {
        empty("No mistakes in this period.", cx).into_any_element()
    } else {
        let columns = [
            Column::text("Item"),
            Column::text("Answer"),
            Column::number("Wrong"),
            Column::number("First try"),
            Column::number("Box"),
            Column::text("Your last wrong answer"),
        ];
        table("trouble", &columns, trouble_rows, cx)
    };

    v_flex()
        .gap_8()
        .child(head)
        .child(columns(
            section("Boxes", Some("Box 5 counts as mastered.".to_string()), boxes, cx),
            section(
                "Accuracy by level",
                Some(first_tries()),
                accuracy_bars("by-level", &report.by_level, color, cx),
                cx,
            ),
        ))
        .child(section("Mastered over time", None, count_area("mastery", report.mastery.clone(), color), cx))
        .children(detail(&report.detail, color, cx))
        .child(section(
            "Trouble items",
            Some("The items you got wrong most often in this period.".to_string()),
            trouble,
            cx,
        ))
}

fn first_tries() -> String {
    format!("First tries in this period; a bar needs at least {MIN_ANSWERS} answers.")
}

fn detail(detail: &Detail, color: Hsla, cx: &App) -> Vec<Div> {
    match detail {
        Detail::Articles { confusion, by_article, by_rule } => {
            let articles = ["der", "die", "das"];
            let rows = articles
                .iter()
                .zip(confusion)
                .map(|(article, chosen)| {
                    let mut row = vec![format!("{article} nouns")];
                    row.extend(chosen.iter().map(u32::to_string));
                    row
                })
                .collect();
            let columns =
                [Column::text("Right article"), Column::number("der"), Column::number("die"), Column::number("das")];
            vec![
                section(
                    "Article mix-ups",
                    Some("What you chose on the first try, by the right article.".to_string()),
                    table("confusion", &columns, rows, cx),
                    cx,
                ),
                super::widgets::columns(
                    section(
                        "Accuracy by article",
                        Some(first_tries()),
                        accuracy_bars("by-article", by_article, color, cx),
                        cx,
                    ),
                    section(
                        "Accuracy by gender rule",
                        Some(
                            "Rules shared by at least 3 nouns; answers after showing the hint don't count.".to_string(),
                        ),
                        accuracy_bars("by-rule", by_rule, color, cx),
                        cx,
                    ),
                ),
            ]
        }
        Detail::PrefixVerbs { by_prefix, separable, inseparable, families } => {
            let split =
                figures([("Separable", split_figure(*separable)), ("Inseparable", split_figure(*inseparable))], cx);
            let rows = families
                .iter()
                .map(|family| {
                    vec![
                        family.base.clone(),
                        family.verbs.to_string(),
                        family.tally.answers.to_string(),
                        percent(family.tally),
                    ]
                })
                .collect();
            let columns = [
                Column::text("Base verb"),
                Column::number("Verbs"),
                Column::number("Answers"),
                Column::number("First try"),
            ];
            vec![
                section(
                    "Accuracy by prefix",
                    Some("Prefixes with at least 5 verbs, weakest first.".to_string()),
                    accuracy_bars("by-prefix", by_prefix, color, cx),
                    cx,
                ),
                section("Separable or not", Some("First-try accuracy.".to_string()), split, cx),
                section(
                    "Verb families",
                    Some("Base verbs with at least 3 prefix verbs, weakest first.".to_string()),
                    table("families", &columns, rows, cx),
                    cx,
                ),
            ]
        }
        Detail::Vocabulary { by_part, by_topic } => vec![super::widgets::columns(
            section("Accuracy by word type", Some(first_tries()), accuracy_bars("by-part", by_part, color, cx), cx),
            section(
                "Accuracy by topic",
                Some("Topics of the lessons the words come from, weakest first.".to_string()),
                accuracy_bars("by-topic", by_topic, color, cx),
                cx,
            ),
        )],
        Detail::LessonReview { by_kind, by_unit } => vec![super::widgets::columns(
            section("Accuracy by exercise type", Some(first_tries()), accuracy_bars("by-type", by_kind, color, cx), cx),
            section(
                "Accuracy by unit",
                Some("Units you've reviewed, weakest first.".to_string()),
                accuracy_bars("by-unit", by_unit, color, cx),
                cx,
            ),
        )],
        Detail::Cases { grid, confusion, by_trigger, slips } => {
            let weak_rows = CASE_ROWS
                .iter()
                .zip(grid.iter())
                .map(|(case, row)| {
                    let mut cells = vec![case.label().to_string()];
                    cells.extend(row.iter().map(|tally| split_figure(*tally)));
                    cells
                })
                .collect();
            let gender_columns = [
                Column::text("Right case"),
                Column::number(CASE_COLUMNS[0].label()),
                Column::number(CASE_COLUMNS[1].label()),
                Column::number(CASE_COLUMNS[2].label()),
                Column::number(CASE_COLUMNS[3].label()),
            ];
            let mix_rows = CASE_ROWS
                .iter()
                .zip(confusion.iter())
                .map(|(case, picked)| {
                    let mut cells = vec![case.label().to_string()];
                    cells.extend(picked.iter().map(u32::to_string));
                    cells
                })
                .collect();
            let case_columns = [
                Column::text("Right case"),
                Column::number(CASE_ROWS[0].label()),
                Column::number(CASE_ROWS[1].label()),
                Column::number(CASE_ROWS[2].label()),
                Column::number(CASE_ROWS[3].label()),
            ];
            let slip_share = match slips.answers {
                0 => "–".to_string(),
                wrong => format!("{} of {wrong}", slips.correct),
            };
            vec![
                section(
                    "Weak spots",
                    Some("First-try accuracy by the right case and gender; answers after the hint don't count.".to_string()),
                    table("weak-spots", &gender_columns, weak_rows, cx),
                    cx,
                ),
                section(
                    "Case mix-ups",
                    Some("The case you picked on the first try, by the right case.".to_string()),
                    table("case-confusion", &case_columns, mix_rows, cx),
                    cx,
                ),
                super::widgets::columns(
                    section("Accuracy by trigger", Some(first_tries()), accuracy_bars("by-trigger", by_trigger, color, cx), cx),
                    section(
                        "Right word, wrong reason",
                        Some("Wrong answers with the right word in another cell: the forms are known, the reasoning isn't yet.".to_string()),
                        figures([("Slips", slip_share)], cx),
                        cx,
                    ),
                ),
            ]
        }
        Detail::IrregularVerbs { parts, by_kind, by_ablaut } => vec![
            super::widgets::columns(
                section(
                    "Which part goes wrong",
                    Some("The auxiliary counts only when you typed one.".to_string()),
                    accuracy_bars("parts", parts, color, cx),
                    cx,
                ),
                section("Accuracy by verb kind", Some(first_tries()), accuracy_bars("by-kind", by_kind, color, cx), cx),
            ),
            section(
                "Accuracy by ablaut pattern",
                Some(
                    "Stem vowels of infinitive–Präteritum–Partizip II, shared by at least 3 strong verbs.".to_string(),
                ),
                accuracy_bars("by-ablaut", by_ablaut, color, cx),
                cx,
            ),
        ],
    }
}

/// `"84% of 31"`.
fn split_figure(tally: Tally) -> String {
    match tally.answers {
        0 => "–".to_string(),
        answers => format!("{} of {answers}", percent(tally)),
    }
}
