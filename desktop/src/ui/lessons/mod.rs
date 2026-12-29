//! Lessons section: a grid of unit cards, a unit's lesson list, and the open
//! lesson (reader, exercises, summary) from `content/lessons/`.
//!
//! The pane owns navigation; [`lesson::LessonView`] owns everything inside one
//! lesson and asks for the next lesson through [`lesson::LessonEvent`].

mod exercise;
mod lesson;

use std::collections::HashMap;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    progress::Progress,
    scroll::ScrollableElement as _,
    tag::Tag,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::content::{
    self,
    lessons::{Lesson, LessonKind, Unit, next_lesson},
};
use crate::practice::review;
use crate::store::{LessonProgress, Store};
use crate::ui::drills::{self, ContinueToLesson, LessonReviewDrill};
use crate::ui::kit::column;
use lesson::LessonEvent;
pub use lesson::LessonView;

fn kind_label(kind: LessonKind) -> &'static str {
    kind.label()
}

/// `"01-erste-schritte"` → `"Unit 01"`.
fn unit_number(unit: &Unit) -> String {
    format!("Unit {}", unit.id.split('-').next().unwrap_or_default())
}

/// `"Erste Schritte (first steps)"` → `"Erste Schritte"`, for breadcrumbs.
fn short_title(unit: &Unit) -> &str {
    unit.title.split(" (").next().unwrap_or(&unit.title).trim()
}

/// `"A1"` or `"A1–A2"` for the levels a unit's lessons span.
fn level_range(unit: &Unit) -> Option<String> {
    let min = unit.lessons.iter().map(|lesson| lesson.level).min()?;
    let max = unit.lessons.iter().map(|lesson| lesson.level).max()?;
    Some(if min == max { min.as_str().to_string() } else { format!("{}–{}", min.as_str(), max.as_str()) })
}

/// Lesson progress from the store; a read error just shows no progress.
fn lesson_progress(cx: &App) -> HashMap<String, LessonProgress> {
    cx.global::<Store>().lesson_progress().unwrap_or_default()
}

/// Width of a lesson's column: lines of about 90 characters, as long as
/// reads comfortably. The breadcrumb and action bar line up with it.
const COLUMN_WIDTH: Rems = rems(48.);

/// A scrolling page body: the scroll owner fills the pane, the inset sits inside it.
///
/// `id` keys the scroll position, so each page starts at the top.
fn scroll_page(id: impl Into<ElementId>, content: impl IntoElement) -> impl IntoElement {
    div().flex_1().min_h_0().overflow_y_scrollbar().id(id).child(div().p_8().child(content))
}

fn heading(title: impl Into<SharedString>, description: impl Into<SharedString>, cx: &App) -> Div {
    v_flex()
        .gap_1()
        .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(description.into()))
}

enum Screen {
    Units,
    Unit(usize),
    Lesson {
        unit: usize,
        index: usize,
        view: Entity<LessonView>,
        _subscription: Subscription,
        /// The warm-up review, shown in place of the lesson while it runs.
        warm_up: Option<(Entity<LessonReviewDrill>, Subscription)>,
    },
}

/// The last active day a warm-up review was offered for, so each break offers one once.
#[derive(Default)]
struct WarmUpOffered(Option<i64>);

impl Global for WarmUpOffered {}

/// Days since the last practice, if opening `lesson` should offer a warm-up review:
/// a lesson without a run, after a break, with lessons done to review, once per break.
fn warm_up_offer(lesson: &Lesson, cx: &mut App) -> Option<i64> {
    let store = cx.global::<Store>();
    let progress = store.lesson_progress().ok()?;
    if progress.contains_key(&lesson.id) || progress.is_empty() {
        return None;
    }
    let last_active = store.active_days().ok()?.last().copied();
    let days = review::warm_up(store.today().ok()?, last_active)?;
    let offered = &mut cx.default_global::<WarmUpOffered>().0;
    if *offered == last_active {
        return None;
    }
    *offered = last_active;
    Some(days)
}

pub struct LessonsPane {
    screen: Screen,
}

impl LessonsPane {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { screen: Screen::Units }
    }

    fn show(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        cx.notify();
    }

    fn open_lesson(&mut self, unit: usize, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let lesson = &content::get().units[unit].lessons[index];
        let has_next = next_lesson(&content::get().units, unit, index).is_some();
        let warm_up = warm_up_offer(lesson, cx);
        let view = cx.new(|cx| LessonView::new(lesson, has_next, warm_up, window, cx));
        let subscription = cx.subscribe_in(&view, window, move |this, _, event, window, cx| match event {
            LessonEvent::OpenNext => match next_lesson(&content::get().units, unit, index) {
                Some((unit, index)) => this.open_lesson(unit, index, window, cx),
                None => this.show(Screen::Unit(unit), cx),
            },
            LessonEvent::WarmUp => this.start_warm_up(window, cx),
        });
        self.show(Screen::Lesson { unit, index, view, _subscription: subscription, warm_up: None }, cx);
    }

    /// Shows the warm-up review in place of the open lesson.
    fn start_warm_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let review = cx.new(|cx| LessonReviewDrill::warm_up(window, cx));
        let subscription = cx.subscribe(&review, |this, _, _: &ContinueToLesson, cx| this.end_warm_up(cx));
        if let Screen::Lesson { view, warm_up, .. } = &mut self.screen {
            view.update(cx, |view, cx| view.dismiss_warm_up(cx));
            *warm_up = Some((review, subscription));
            cx.notify();
        }
    }

    /// Back from the warm-up review to the lesson.
    fn end_warm_up(&mut self, cx: &mut Context<Self>) {
        if let Screen::Lesson { warm_up, .. } = &mut self.screen {
            *warm_up = None;
            cx.notify();
        }
    }

    /// Opens a lesson's reader, for `helpers/screenshots`.
    #[cfg(feature = "screenshots")]
    pub fn open(
        &mut self,
        unit: usize,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<LessonView> {
        self.open_lesson(unit, index, window, cx);
        let Screen::Lesson { view, .. } = &self.screen else { unreachable!("just opened a lesson") };
        view.clone()
    }

    fn render_units(&self, cx: &mut Context<Self>) -> AnyElement {
        let progress = lesson_progress(cx);
        let units = &content::get().units;
        let cards =
            units.iter().enumerate().map(|(index, unit)| {
                let done = unit.lessons.iter().filter(|lesson| progress.contains_key(&lesson.id)).count();
                let total = unit.lessons.len();
                div()
                    .id(SharedString::from(unit.id.clone()))
                    .p_4()
                    .gap_3()
                    .flex()
                    .flex_col()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .cursor_pointer()
                    .hover(|style| style.bg(cx.theme().list_hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.show(Screen::Unit(index), cx)))
                    .child(
                        h_flex()
                            .justify_between()
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(unit_number(unit)))
                            .children(level_range(unit).map(|levels| Tag::secondary().small().child(levels))),
                    )
                    .child(div().font_weight(FontWeight::MEDIUM).child(unit.title.clone()))
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{done} of {total} lessons done")),
                            )
                            .child(
                                Progress::new(SharedString::from(format!("{}-progress", unit.id)))
                                    .value(if total == 0 { 0. } else { done as f32 * 100. / total as f32 }),
                            ),
                    )
            });

        let body = v_flex()
            .gap_6()
            .child(heading("Lessons", "Work through the syllabus one lesson at a time.", cx))
            .when(units.is_empty(), |this| {
                this.child(div().text_sm().text_color(cx.theme().muted_foreground).child("No lessons yet."))
            })
            .child(div().grid().grid_cols(2).gap_4().children(cards));
        v_flex().size_full().child(scroll_page("lesson-units", body)).into_any_element()
    }

    fn render_unit(&self, unit_index: usize, cx: &mut Context<Self>) -> AnyElement {
        let unit = &content::get().units[unit_index];
        let progress = lesson_progress(cx);
        let rows = unit.lessons.iter().enumerate().map(|(index, lesson)| {
            lesson_row(lesson, progress.get(&lesson.id), cx)
                .on_click(cx.listener(move |this, _, window, cx| this.open_lesson(unit_index, index, window, cx)))
        });

        let body = v_flex()
            .gap_6()
            .child(heading(unit.title.clone(), format!("{} · {} lessons", unit_number(unit), unit.lessons.len()), cx))
            .child(
                v_flex()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .overflow_hidden()
                    .children(rows),
            );

        v_flex()
            .size_full()
            .child(top_bar(
                "back-to-units",
                "All units",
                cx.listener(|this, _, _, cx| this.show(Screen::Units, cx)),
                unit_number(unit),
                cx,
            ))
            .child(scroll_page(SharedString::from(format!("unit-{}", unit.id)), body))
            .into_any_element()
    }
}

fn lesson_row(lesson: &Lesson, progress: Option<&LessonProgress>, cx: &App) -> Stateful<Div> {
    let number = lesson.id.rsplit('/').next().unwrap_or_default().split('-').next().unwrap_or_default().to_string();
    let status = match progress {
        Some(progress) => {
            let (correct, total) = progress.best;
            h_flex()
                .gap_1()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::CircleCheck).small().text_color(cx.theme().success))
                .child(format!("Best {correct}/{total}"))
        }
        None => h_flex()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(format!("{} exercises", lesson.item_count())),
    };

    h_flex()
        .id(SharedString::from(lesson.id.clone()))
        .gap_4()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .cursor_pointer()
        .hover(|style| style.bg(cx.theme().list_hover))
        .child(div().w_6().text_sm().text_color(cx.theme().muted_foreground).child(number))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_x_2()
                        .gap_y_1()
                        .child(div().font_weight(FontWeight::MEDIUM).child(lesson.title.clone()))
                        .child(Tag::secondary().small().child(kind_label(lesson.kind))),
                )
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(lesson.summary.clone())),
        )
        .child(status)
        .child(Icon::new(IconName::ChevronRight).small().text_color(cx.theme().muted_foreground))
}

/// A back button and a breadcrumb label above a page.
fn top_bar(
    id: &'static str,
    back_label: impl Into<SharedString>,
    on_back: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    crumb: impl Into<SharedString>,
    cx: &App,
) -> Div {
    h_flex()
        .px_4()
        .pt_4()
        .gap_2()
        .child(Button::new(id).ghost().small().icon(IconName::ChevronLeft).label(back_label).on_click(on_back))
        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(crumb.into()))
}

impl Render for LessonsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.screen {
            Screen::Units => self.render_units(cx),
            &Screen::Unit(unit) => self.render_unit(unit, cx),
            Screen::Lesson { unit, index, warm_up: Some((review, _)), .. } => {
                let lesson = &content::get().units[*unit].lessons[*index];
                v_flex()
                    .size_full()
                    .child(column(
                        rems(COLUMN_WIDTH.0 + 4.),
                        top_bar(
                            "back-to-lesson",
                            "Back to the lesson",
                            cx.listener(|this, _, _, cx| this.end_warm_up(cx)),
                            format!("Review before “{}”", lesson.title),
                            cx,
                        ),
                    ))
                    .child(div().flex_1().min_h_0().key_context(drills::CONTEXT).child(review.clone()))
                    .into_any_element()
            }
            Screen::Lesson { unit, index, view, .. } => {
                let (unit, index) = (*unit, *index);
                let unit_data = &content::get().units[unit];
                v_flex()
                    .size_full()
                    // The bar's inset is 1rem to the page's 2rem; 4rem wider keeps the back
                    // button 1rem left of the lesson column, as it sits in a narrow window.
                    .child(column(
                        rems(COLUMN_WIDTH.0 + 4.),
                        top_bar(
                            "back-to-unit",
                            short_title(unit_data).to_string(),
                            cx.listener(move |this, _, _, cx| this.show(Screen::Unit(unit), cx)),
                            format!("{} · Lesson {} of {}", unit_number(unit_data), index + 1, unit_data.lessons.len()),
                            cx,
                        ),
                    ))
                    .child(div().flex_1().min_h_0().child(view.clone()))
                    .into_any_element()
            }
        }
    }
}
