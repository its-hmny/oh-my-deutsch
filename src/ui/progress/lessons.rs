//! The Lessons tab.

use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, progress::Progress, v_flex};
use gpui_kit::*;

use super::widgets::{Column, accuracy_bars, columns, empty, progress_row, section, table};
use crate::stats::lessons::LessonsReport;

pub fn render(report: &LessonsReport, color: Hsla, cx: &App) -> Div {
    let course = progress_row(
        "course",
        "Whole course",
        100. * report.done as f32 / report.total.max(1) as f32,
        format!("{} of {} lessons done", report.done, report.total),
        color,
        cx,
    );
    if report.done == 0 {
        return v_flex()
            .gap_8()
            .child(course)
            .child(empty("No lessons run yet. Finish a lesson's exercises to see it here.", cx));
    }

    let revisit: AnyElement = if report.revisit.is_empty() {
        empty("Nothing to revisit: every lesson you've done scored 80% or more in the last 30 days.", cx)
            .into_any_element()
    } else {
        let rows = report
            .revisit
            .iter()
            .map(|lesson| {
                vec![lesson.title.clone(), format!("{}/{}", lesson.best.0, lesson.best.1), lesson.last_run.clone()]
            })
            .collect();
        let columns =
            [Column::text("Lesson"), Column::number("Best"), Column { width: Some(9.), ..Column::number("Last run") }];
        table("revisit", &columns, rows, cx)
    };

    let units = v_flex().gap_8().children(report.units.iter().enumerate().map(|(ix, unit)| {
        let rows = unit
            .lessons
            .iter()
            .map(|lesson| {
                vec![
                    lesson.title.clone(),
                    lesson.best.map_or_else(|| "–".to_string(), |(correct, total)| format!("{correct}/{total}")),
                    lesson.runs.to_string(),
                    lesson.last_run.clone().unwrap_or_else(|| "–".to_string()),
                ]
            })
            .collect();
        let columns = [
            Column::text("Lesson"),
            Column::number("Best"),
            Column::number("Runs"),
            Column { width: Some(9.), ..Column::number("Last run") },
        ];
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_4()
                    .child(
                        div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(unit.title.clone()),
                    )
                    .child(div().flex_none().text_sm().text_color(cx.theme().muted_foreground).child(format!(
                        "{} of {} done",
                        unit.done,
                        unit.lessons.len()
                    ))),
            )
            .child(
                Progress::new(SharedString::from(format!("unit-{ix}")))
                    .small()
                    .color(color)
                    .value(100. * unit.done as f32 / unit.lessons.len().max(1) as f32),
            )
            .child(table(format!("unit-table-{ix}"), &columns, rows, cx))
    }));

    v_flex()
        .gap_8()
        .child(course)
        .child(section(
            "Lessons to revisit",
            Some("Best score under 80%, or last run 30 or more days ago.".to_string()),
            revisit,
            cx,
        ))
        .child(columns(
            section(
                "Accuracy by exercise type",
                Some("Scored runs in this period, weakest first.".to_string()),
                accuracy_bars("by-exercise", &report.by_exercise, color, cx),
                cx,
            ),
            section(
                "Accuracy by lesson kind",
                Some("Scored runs in this period.".to_string()),
                accuracy_bars("by-lesson-kind", &report.by_kind, color, cx),
                cx,
            ),
        ))
        .child(section("Units", None, units, cx))
}
