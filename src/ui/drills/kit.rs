//! Shared building blocks so every drill looks and behaves the same.
//!
//! Each drill screen follows one flow:
//! 1. [`frame`] → [`header`] (progress) → [`prompt`] (the item, its level, and a
//!    [`hint`] the learner can reveal with ⌘E before answering).
//! 2. After answering: [`verdict`] plus a [`details`] card with everything worth
//!    memorising, then [`actions`] (Next, and "I was right" when the answer was wrong).
//! 3. When the queue is empty: [`summary`].

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    group_box::GroupBox,
    h_flex,
    kbd::Kbd,
    progress::Progress,
    tag::Tag,
    v_flex,
};
use gpui_kit::*;

use crate::content::Level;
use crate::practice::Drill;
use crate::practice::session::Session;
use crate::store::Store;

/// Width of the drill column.
const COLUMN_WIDTH: Pixels = px(560.);

/// A key hint, e.g. `kbd("cmd-e")`.
pub fn kbd(keystroke: &'static str) -> Kbd {
    Kbd::new(Keystroke::parse(keystroke).expect("valid keystroke"))
}

/// The drill page: a scrollable, centred column with an optional error above the content.
pub fn frame(id: &'static str, error: Option<SharedString>, content: impl IntoElement) -> Stateful<Div> {
    v_flex().id(id).size_full().overflow_y_scroll().items_center().p_8().child(
        v_flex()
            .w_full()
            .max_w(COLUMN_WIDTH)
            .gap_6()
            .children(error.map(|err| Alert::error(SharedString::from(format!("{id}-error")), err)))
            .child(content),
    )
}

/// Progress bar with "N left" and the running score.
pub fn header(id: &'static str, session: &Session, cx: &App) -> Div {
    // Wrong items are re-queued, so an item is done once it's answered correctly.
    let done = session.correct as f32;
    let progress = 100. * done / (done + session.remaining() as f32).max(1.);
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!("{} left", session.remaining()))
                .child(format!("{} / {} correct", session.correct, session.answered)),
        )
        .child(Progress::new(SharedString::from(format!("{id}-progress"))).value(progress))
}

/// The item being asked, its CEFR level, and the hint row below it.
pub fn prompt(text: impl Into<SharedString>, level: Level, hint: impl IntoElement) -> Div {
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(div().text_3xl().font_weight(FontWeight::SEMIBOLD).child(text.into()))
                .child(Tag::secondary().small().child(level.as_str())),
        )
        .child(div().min_h_8().child(hint))
}

/// Before answering: a "Show hint" button (⌘E), or the hint once revealed.
pub fn hint(
    revealed: bool,
    text: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    if revealed {
        return h_flex()
            .gap_2()
            .text_color(cx.theme().muted_foreground)
            .child(Icon::new(IconName::Info).small())
            .child(div().italic().child(text.into()))
            .into_any_element();
    }
    Button::new("show-hint")
        .ghost()
        .small()
        .tab_stop(false)
        .icon(IconName::Eye)
        .label("Show hint")
        .child(kbd("cmd-e"))
        .on_click(on_click)
        .into_any_element()
}

/// How an answer was judged.
pub enum Outcome {
    Correct,
    /// Accepted with a typo.
    Close {
        answer: String,
        expected: String,
    },
    Wrong,
}

impl Outcome {
    pub fn is_correct(&self) -> bool {
        !matches!(self, Outcome::Wrong)
    }
}

/// The verdict line shown after answering.
pub fn verdict(outcome: &Outcome, cx: &App) -> Div {
    let theme = cx.theme();
    let (icon, color, title) = match outcome {
        Outcome::Correct => (IconName::CircleCheck, theme.success, "Correct"),
        Outcome::Close { .. } => (IconName::CircleCheck, theme.warning, "Almost: accepted with a typo"),
        Outcome::Wrong => (IconName::CircleX, theme.danger, "Wrong"),
    };
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .text_lg()
                .text_color(color)
                .font_weight(FontWeight::SEMIBOLD)
                .child(Icon::new(icon))
                .child(title),
        )
        .children(match outcome {
            Outcome::Close { answer, expected } => {
                Some(div().text_sm().child(format!("You typed “{answer}”, expected “{expected}”.")))
            }
            _ => None,
        })
}

/// The card with everything worth memorising, shown after every answer.
pub fn details(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex().gap_3().p_4().rounded(theme.radius).border_1().border_color(theme.border)
}

/// A labelled line inside [`details`].
pub fn detail(label: &'static str, value: impl IntoElement, cx: &App) -> Div {
    v_flex().gap_0p5().child(div().text_xs().text_color(cx.theme().muted_foreground).child(label)).child(value)
}

/// "I was right" (⌘Enter, only when `on_override` is given) and "Next" (Enter), right-aligned.
pub fn actions(
    on_next: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_override: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> Div {
    h_flex()
        .gap_2()
        .justify_end()
        .children(on_override.map(|on_click| {
            Button::new("i-was-right")
                .outline()
                .tab_stop(false)
                .label("I was right")
                .child(kbd("cmd-enter"))
                .on_click(on_click)
        }))
        .child(Button::new("next").primary().tab_stop(false).label("Next").child(kbd("enter")).on_click(on_next))
}

/// End-of-session screen. `review` lists the missed items as `(item, what to remember)`.
pub fn summary(
    drill: Drill,
    session: &Session,
    review: Vec<(String, String)>,
    on_new_session: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let muted = cx.theme().muted_foreground;
    // Wrong items come back until answered right, so `correct` is the number of distinct items.
    let result = match (100 * session.correct).checked_div(session.answered) {
        Some(accuracy) => format!(
            "{} of {} right on the first try · {accuracy}% of answers correct",
            session.first_try, session.correct
        ),
        None => "Nothing to practise right now.".to_string(),
    };
    let stats = cx.global::<Store>().stats(drill).unwrap_or_default();
    let overall = format!("Overall: {} seen · {} mastered · {} due", stats.seen, stats.mastered, stats.due);

    let review: AnyElement = if review.is_empty() {
        div().text_sm().text_color(muted).child("No mistakes this session.").into_any_element()
    } else {
        v_flex()
            .id("review")
            .overflow_y_scroll()
            .gap_1()
            .children(review.into_iter().map(|(item, remember)| {
                h_flex()
                    .gap_3()
                    .child(div().w_48().flex_none().font_weight(FontWeight::MEDIUM).child(item))
                    .child(div().text_color(muted).child(remember))
            }))
            .into_any_element()
    };

    v_flex()
        .gap_4()
        .child(
            v_flex()
                .gap_1()
                .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Session complete"))
                .child(result)
                .child(div().text_sm().text_color(muted).child(overall)),
        )
        .child(GroupBox::new().title("To review").child(review))
        .child(
            h_flex().justify_end().child(
                Button::new("new-session")
                    .primary()
                    .tab_stop(false)
                    .icon(IconName::RotateCw)
                    .label("New session")
                    .child(kbd("enter"))
                    .on_click(on_new_session),
            ),
        )
}
