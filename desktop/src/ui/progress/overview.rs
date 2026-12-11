//! The Overview tab.

use gpui_kit::component::v_flex;
use gpui_kit::*;

use super::Tab;
use super::widgets::{accuracy_line, empty, figures, percent, progress_row, section, time_bars};
use crate::stats::Overview;

pub fn render(overview: &Overview, color: Hsla, cx: &App) -> Div {
    let streak = match overview.streak {
        1 => "1 day".to_string(),
        days => format!("{days} days"),
    };
    let head = figures(
        [
            ("Due now", overview.due.to_string()),
            ("Streak", streak),
            ("Answers", overview.answers.to_string()),
            ("Accuracy", percent(overview.accuracy)),
        ],
        cx,
    );

    if overview.answers == 0 && overview.vocabulary.iter().all(|vocabulary| vocabulary.seen == 0) {
        return v_flex()
            .gap_8()
            .child(head)
            .child(empty("No answers yet. Practise a drill or a lesson to see your progress here.", cx));
    }

    let activity = overview.activity.iter().map(|point| (point.bucket.clone(), point.answers as f32)).collect();
    let accuracy = overview.activity.iter().map(|point| (point.bucket.clone(), point.accuracy)).collect();
    let minutes: Vec<_> = overview.activity.iter().map(|point| (point.bucket.clone(), point.minutes)).collect();
    let time = if minutes.iter().all(|(_, minutes)| *minutes == 0.) {
        empty("No timed sessions in this period.", cx).into_any_element()
    } else {
        time_bars("time-practised", minutes, |minutes| format!("{minutes:.0} min"), color).into_any_element()
    };

    let vocabulary = v_flex().gap_3().children(overview.vocabulary.iter().map(|vocabulary| {
        let value = 100. * vocabulary.mastered as f32 / vocabulary.total.max(1) as f32;
        let numbers = format!("{} mastered · {} seen of {}", vocabulary.mastered, vocabulary.seen, vocabulary.total);
        progress_row(
            SharedString::from(format!("vocabulary-{}", vocabulary.drill.as_str())),
            super::drill_label(vocabulary.drill),
            value,
            numbers,
            Tab::Drill(vocabulary.drill).color(cx),
            cx,
        )
    }));

    v_flex()
        .gap_8()
        .child(head)
        .child(section(
            "Activity",
            Some("Drill answers and lesson exercises.".to_string()),
            time_bars("activity", activity, |answers| format!("{answers:.0}"), color),
            cx,
        ))
        .child(section(
            "Accuracy",
            Some("Right on the first try; retries in a session don't count.".to_string()),
            accuracy_line("accuracy", accuracy, color, cx),
            cx,
        ))
        .child(section(
            "Time practised",
            Some("Estimated from your answers; long breaks don't count.".to_string()),
            time,
            cx,
        ))
        .child(section("Vocabulary", None, vocabulary, cx))
}
