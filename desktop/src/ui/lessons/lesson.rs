//! One open lesson, in three steps: read the body, work through the exercise
//! groups one page at a time, then see the summary.
//!
//! Keyboard: `Enter` in an answer field checks it and moves to the next open
//! field; once a group is complete, focus moves to "Next" so `Enter` goes on.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent},
    progress::Progress,
    tag::Tag,
    text::TextView,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::exercise::{Answer, Run, RunGroup, RunItem};
use super::{COLUMN_WIDTH, kind_label, scroll_page};
use crate::content::lessons::{ExerciseKind, Item, Lesson};
use crate::practice::check::Verdict;
use crate::store::{GroupScore, Store};
use crate::ui::kit::column;

pub enum LessonEvent {
    /// The learner finished and wants the following lesson.
    OpenNext,
    /// The learner took the warm-up review offered before the lesson.
    WarmUp,
}

enum Step {
    Reading,
    Exercises,
    Summary,
}

pub struct LessonView {
    lesson: &'static Lesson,
    has_next: bool,
    step: Step,
    run: Option<Run>,
    /// The run was started and hasn't reached its summary yet.
    in_progress: bool,
    /// When the current run started, for time practised in Progress.
    started_at: i64,
    /// Counts runs, so each run's pages get fresh scroll positions.
    round: usize,
    /// The score of the last scored run, shown after a practice round.
    scored: Option<(usize, usize)>,
    next_focus: FocusHandle,
    error: Option<SharedString>,
    /// Days since the last practice, while a warm-up review is offered.
    warm_up: Option<i64>,
}

impl EventEmitter<LessonEvent> for LessonView {}

impl LessonView {
    /// `warm_up` offers a review first: the days since the last practice.
    pub fn new(
        lesson: &'static Lesson,
        has_next: bool,
        warm_up: Option<i64>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            lesson,
            has_next,
            step: Step::Reading,
            run: None,
            in_progress: false,
            started_at: 0,
            round: 0,
            scored: None,
            next_focus: cx.focus_handle(),
            error: None,
            warm_up,
        }
    }

    /// Hides the warm-up offer, after it was skipped or taken.
    pub fn dismiss_warm_up(&mut self, cx: &mut Context<Self>) {
        self.warm_up = None;
        cx.notify();
    }

    /// The offer of a short review before a new lesson, after a break.
    fn render_warm_up(&self, days: i64, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        h_flex()
            .flex_wrap()
            .gap_4()
            .justify_between()
            .items_center()
            .p_4()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .child(
                v_flex()
                    .gap_0p5()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("It's been {days} days. A 5-minute review first?")),
                    )
                    .child(div().text_sm().text_color(theme.muted_foreground).child(format!(
                        "{} items from the lessons you've done.",
                        crate::practice::review::WARM_UP_LENGTH
                    ))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("skip-warm-up")
                            .ghost()
                            .label("Skip")
                            .on_click(cx.listener(|this, _, _, cx| this.dismiss_warm_up(cx))),
                    )
                    .child(
                        Button::new("start-warm-up")
                            .outline()
                            .icon(IconName::RotateCw)
                            .label("Review first")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(LessonEvent::WarmUp))),
                    ),
            )
    }

    fn start(&mut self, mut run: Run, window: &mut Window, cx: &mut Context<Self>) {
        let inputs: Vec<_> = run.inputs().map(|(g, i, input)| (g, i, input.clone())).collect();
        for (g, i, input) in inputs {
            run.keep(cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.check(g, i, window, cx);
                }
            }));
        }
        self.run = Some(run);
        self.round += 1;
        self.step = Step::Exercises;
        self.in_progress = true;
        self.started_at = cx.global::<Store>().now();
        self.focus_next_open(window, cx);
        cx.notify();
    }

    /// Starts the exercises, for `helpers/screenshots`.
    #[cfg(feature = "screenshots")]
    pub fn start_exercises(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start_full(window, cx);
    }

    fn start_full(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let run = Run::full(self.lesson, window, cx);
        self.start(run, window, cx);
    }

    fn start_missed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = &self.run else { return };
        let missed = run.missed(window, cx);
        self.start(missed, window, cx);
    }

    fn resume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step = Step::Exercises;
        self.focus_next_open(window, cx);
        cx.notify();
    }

    fn show_reading(&mut self, cx: &mut Context<Self>) {
        self.step = Step::Reading;
        cx.notify();
    }

    /// Focuses the next open item if it's an answer field, or "Next" once the group is complete.
    ///
    /// An open choice item takes no focus, so a field further down doesn't scroll it away.
    fn focus_next_open(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = &self.run else { return };
        match run.group().items.iter().position(|item| !item.is_answered()) {
            Some(i) => {
                if let Some(input) = run.input(run.current, i) {
                    input.update(cx, |state, cx| state.focus(window, cx));
                }
            }
            None => self.next_focus.focus(window, cx),
        }
    }

    /// Runs `update` on the current run, then moves focus on and re-renders.
    fn update_run(&mut self, window: &mut Window, cx: &mut Context<Self>, update: impl FnOnce(&mut Run, &App)) {
        let Some(run) = &mut self.run else { return };
        update(run, cx);
        self.focus_next_open(window, cx);
        cx.notify();
    }

    fn check(&mut self, g: usize, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.update_run(window, cx, |run, cx| {
            run.check_typed(g, i, cx);
        });
    }

    fn go_to(&mut self, group: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.update_run(window, cx, |run, _| run.current = group);
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        let Some(run) = &self.run else { return };
        if run.scored {
            self.scored = Some((run.correct(), run.total()));
            let groups: Vec<_> = run
                .groups
                .iter()
                .map(|group| GroupScore {
                    kind: group.group.kind,
                    correct: group.correct() as u32,
                    total: group.items.len() as u32,
                })
                .collect();
            self.error = cx
                .global_mut::<Store>()
                .record_lesson_run(&self.lesson.id, self.started_at, &groups)
                .err()
                .map(|err| format!("Couldn't save the result: {err}").into());
        }
        self.step = Step::Summary;
        self.in_progress = false;
        cx.notify();
    }

    fn render_reading(&self, cx: &mut Context<Self>) -> AnyElement {
        let lesson = self.lesson;
        let header = v_flex()
            .gap_2()
            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(lesson.title.clone()))
            .child(
                h_flex()
                    .gap_2()
                    .child(Tag::secondary().small().child(lesson.level.as_str()))
                    .child(Tag::secondary().small().child(kind_label(lesson.kind))),
            )
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(lesson.summary.clone()));
        let warm_up = self.warm_up.map(|days| self.render_warm_up(days, cx));
        let body = v_flex()
            .gap_6()
            .children(warm_up)
            .child(header)
            .child(TextView::markdown(SharedString::from(format!("{}-body", lesson.id)), lesson.body.clone()));

        let groups = lesson.exercises.len();
        let footer = (groups > 0).then(|| {
            footer_bar()
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!(
                    "{} exercises in {} groups",
                    lesson.item_count(),
                    groups
                )))
                .child(if self.in_progress {
                    Button::new("continue-exercises")
                        .primary()
                        .label("Continue exercises")
                        .on_click(cx.listener(|this, _, window, cx| this.resume(window, cx)))
                } else {
                    Button::new("start-exercises")
                        .primary()
                        .label("Start exercises")
                        .on_click(cx.listener(|this, _, window, cx| this.start_full(window, cx)))
                })
        });

        page(SharedString::from(format!("{}-reader", lesson.id)), body, footer, cx)
    }

    fn render_exercises(&self, run: &Run, cx: &mut Context<Self>) -> AnyElement {
        let g = run.current;
        let group = run.group();
        let instructions = match group.group.kind {
            ExerciseKind::Konjugiere => format!("Conjugate {}", group.group.instructions),
            _ => group.group.instructions.clone(),
        };
        let header = v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("Übungen · {} of {}", g + 1, run.groups.len()))
                    .when(!run.scored, |this| this.child(Tag::warning().outline().small().child("Practice round"))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(Tag::secondary().small().child(group.group.kind.name()))
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(instructions)),
            );

        let reading = group.group.text.as_ref().map(|text| {
            div().p_4().rounded(cx.theme().radius).bg(cx.theme().muted).child(TextView::markdown(
                SharedString::from(format!("lesen-{}-{g}", self.lesson.id)),
                hard_breaks(text),
            ))
        });

        let items: AnyElement = match group.group.kind {
            ExerciseKind::Zuordnen => self.render_matching(g, group, cx).into_any_element(),
            _ => v_flex()
                .gap_5()
                .children(group.items.iter().enumerate().map(|(i, item)| self.render_item(g, i, item, group, cx)))
                .into_any_element(),
        };

        let body = v_flex().gap_6().child(header).children(reading).child(items);

        let answered = group.items.iter().filter(|item| item.is_answered()).count();
        let complete = group.is_complete();
        let footer = footer_bar()
            .child(
                Button::new("back-to-reading")
                    .ghost()
                    .small()
                    .icon(IconName::BookOpen)
                    .label("Lesson")
                    .on_click(cx.listener(|this, _, _, cx| this.show_reading(cx))),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{answered} of {} answered", group.items.len())),
                    )
                    .when(g > 0, |this| {
                        this.child(
                            Button::new("previous-group")
                                .outline()
                                .label("Previous")
                                .on_click(cx.listener(move |this, _, window, cx| this.go_to(g - 1, window, cx))),
                        )
                    })
                    .child(
                        Button::new("next-group")
                            .primary()
                            .label(if run.is_last_group() { "Finish" } else { "Next" })
                            .disabled(!complete)
                            .track_focus(&self.next_focus)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let last = this.run.as_ref().is_some_and(|run| run.is_last_group());
                                if last {
                                    this.finish(cx);
                                } else {
                                    this.go_to(g + 1, window, cx);
                                }
                            })),
                    ),
            );

        page(SharedString::from(format!("{}-run{}-group{g}", self.lesson.id, self.round)), body, Some(footer), cx)
    }

    fn render_item(&self, g: usize, i: usize, run_item: &RunItem, group: &RunGroup, cx: &mut Context<Self>) -> Div {
        let number = div().w_6().flex_none().text_color(cx.theme().muted_foreground).child(format!("{}.", i + 1));
        match run_item.item {
            Item::Typed { prompt, hint, accepted } => {
                let input = self.run.as_ref().and_then(|run| run.input(g, i)).expect("typed items have an input");
                let answered = run_item.is_answered();
                let conjugation = group.group.kind == ExerciseKind::Konjugiere;
                let field = h_flex()
                    .flex_wrap()
                    .gap_x_3()
                    .gap_y_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(rems(8.))
                            .max_w(rems(if conjugation { 14. } else { 22. }))
                            .child(Input::new(input).disabled(answered)),
                    )
                    .when(!answered, |this| {
                        this.child(
                            Button::new(SharedString::from(format!("check-{g}-{i}")))
                                .outline()
                                .label("Check")
                                .on_click(cx.listener(move |this, _, window, cx| this.check(g, i, window, cx))),
                        )
                    })
                    .children(self.typed_feedback(g, i, &run_item.answer, cx));
                // Like the drills, a wrong answer shows the right one straight away.
                let revealed = matches!(run_item.answer, Answer::Typed { verdict: Verdict::Wrong, overridden: false })
                    .then(|| div().text_sm().child(format!("Answer: {}", accepted.join(" / "))));

                if conjugation {
                    return v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_3()
                                .child(
                                    div().w(rems(6.)).flex_none().font_weight(FontWeight::MEDIUM).child(prompt.clone()),
                                )
                                .child(field.flex_1().min_w_0()),
                        )
                        .children(revealed.map(|answer| answer.pl(rems(6.75))));
                }

                h_flex().items_start().child(number).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(h_flex().flex_wrap().gap_x_2().child(prompt.clone()).children(hint.as_ref().map(
                            |hint| {
                                div().text_sm().text_color(cx.theme().muted_foreground).child(TextView::markdown(
                                    SharedString::from(format!("hint-{}-{g}-{i}", self.lesson.id)),
                                    format!("({hint})"),
                                ))
                            },
                        )))
                        .child(field)
                        .children(revealed),
                )
            }
            Item::Choice { .. } | Item::TrueFalse { .. } => self.render_choice(g, i, number, run_item, cx),
            Item::Pair { .. } => unreachable!("pairs are rendered by `render_matching`"),
        }
    }

    /// The inline status after a typed answer was checked, with its follow-up actions.
    fn typed_feedback(&self, g: usize, i: usize, answer: &Answer, cx: &mut Context<Self>) -> Option<Div> {
        let Answer::Typed { verdict, overridden } = answer else { return None };
        let theme = cx.theme();
        Some(match verdict {
            Verdict::Correct => status(IconName::CircleCheck, theme.success, "Correct"),
            Verdict::Wrong if *overridden => status(IconName::CircleCheck, theme.success, "Counted as correct"),
            Verdict::Wrong => status(IconName::CircleX, theme.danger, "Wrong").child(
                Button::new(SharedString::from(format!("override-{g}-{i}")))
                    .outline()
                    .xsmall()
                    .label("I was right")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.update_run(window, cx, |run, _| run.override_correct(g, i));
                    })),
            ),
        })
    }

    /// A multiple-choice or richtig/falsch item. After a pick the right option is always highlighted.
    fn render_choice(&self, g: usize, i: usize, number: Div, run_item: &RunItem, cx: &mut Context<Self>) -> Div {
        let (prompt, options, correct): (_, Vec<&str>, _) = match run_item.item {
            Item::Choice { prompt, options, correct } => {
                (prompt, options.iter().map(String::as_str).collect(), *correct)
            }
            Item::TrueFalse { prompt, answer } => (prompt, vec!["richtig", "falsch"], if *answer { 0 } else { 1 }),
            _ => unreachable!("only choice items are rendered as choices"),
        };
        let picked = match run_item.answer {
            Answer::Picked { option } => Some(option),
            _ => None,
        };
        let buttons: Vec<_> = options
            .into_iter()
            .enumerate()
            .map(|(o, option)| {
                let button =
                    Button::new(SharedString::from(format!("option-{g}-{i}-{o}"))).small().label(option.to_string());
                match picked {
                    None => {
                        button.outline().on_click(cx.listener(move |this, _, window, cx| {
                            this.update_run(window, cx, |run, _| run.pick(g, i, o))
                        }))
                    }
                    Some(p) if p == o && o == correct => button.success(),
                    Some(p) if p == o => button.danger(),
                    Some(_) if o == correct => button.success().outline(),
                    Some(_) => button.outline().disabled(true),
                }
            })
            .collect();

        let feedback = match picked {
            Some(p) if p == correct => Some(status(IconName::CircleCheck, cx.theme().success, "Correct")),
            Some(_) => Some(status(IconName::CircleX, cx.theme().danger, "Wrong")),
            None => None,
        };

        h_flex().items_start().child(number).child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(prompt.clone())
                .child(h_flex().flex_wrap().gap_2().children(buttons).children(feedback.map(|f| f.ml_2()))),
        )
    }

    fn render_matching(&self, g: usize, group: &RunGroup, cx: &mut Context<Self>) -> Div {
        let matching = group.matching.as_ref().expect("Zuordnen groups have a board");
        let wrong = matching.wrong;
        let pair_state = |index: usize| match group.items[index].answer {
            Answer::Matched { missed } => Some(missed),
            _ => None,
        };
        let colored = |button: Button, missed: bool| if missed { button.warning() } else { button.success() };

        let left = group.items.iter().enumerate().map(|(index, item)| {
            let Item::Pair { left, .. } = item.item else { unreachable!("Zuordnen items are pairs") };
            let button = Button::new(SharedString::from(format!("left-{g}-{index}"))).label(left.clone()).w_full();
            if let Some(missed) = pair_state(index) {
                return colored(button, missed);
            }
            let button = if matching.selected == Some(index) {
                button.primary()
            } else if wrong.is_some_and(|(l, _)| l == index) {
                button.danger()
            } else {
                button.outline()
            };
            button.on_click(cx.listener(move |this, _, window, cx| {
                this.update_run(window, cx, |run, _| run.select_left(g, index));
            }))
        });

        let right = matching.right_order.iter().map(|&index| {
            let Item::Pair { right, .. } = group.items[index].item else { unreachable!("Zuordnen items are pairs") };
            let button = Button::new(SharedString::from(format!("right-{g}-{index}"))).label(right.clone()).w_full();
            if let Some(missed) = pair_state(index) {
                return colored(button, missed);
            }
            let button = if wrong.is_some_and(|(_, r)| r == index) {
                button.danger()
            } else {
                button.outline().disabled(matching.selected.is_none())
            };
            button.on_click(cx.listener(move |this, _, window, cx| {
                this.update_run(window, cx, |run, _| run.select_right(g, index));
            }))
        });

        let hint = if group.is_complete() {
            "All pairs matched."
        } else if matching.selected.is_some() {
            "Now pick its match on the right."
        } else {
            "Pick a word on the left, then its match on the right."
        };

        v_flex().gap_3().child(div().text_sm().text_color(cx.theme().muted_foreground).child(hint)).child(
            h_flex()
                .items_start()
                .gap_6()
                .child(v_flex().w(rems(16.)).gap_2().children(left))
                .child(v_flex().w(rems(16.)).gap_2().children(right)),
        )
    }

    fn render_summary(&self, run: &Run, cx: &mut Context<Self>) -> AnyElement {
        let (correct, total) = (run.correct(), run.total());
        let missed = total - correct;
        let title = match (run.scored, missed) {
            (true, 0) => "Perfect!".to_string(),
            (true, _) => "Lesson complete".to_string(),
            (false, 0) => "All fixed".to_string(),
            (false, _) => "Practice round done".to_string(),
        };
        let subtitle = if run.scored {
            "Your result is saved.".to_string()
        } else {
            match self.scored {
                Some((c, t)) => format!("Practice rounds don't change your score ({c} of {t})."),
                None => "Practice rounds don't change your score.".to_string(),
            }
        };

        let groups = run.groups.iter().map(|group| {
            h_flex()
                .gap_3()
                .py_2()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(Tag::secondary().small().child(group.group.kind.name()))
                .child(div().flex_1().text_sm().child(group.group.instructions.clone()))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!(
                    "{} / {}",
                    group.correct(),
                    group.items.len()
                )))
        });

        let body = v_flex()
            .gap_6()
            .max_w(rems(40.))
            .child(
                v_flex()
                    .gap_2()
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(subtitle)),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(div().text_xl().child(format!("{correct} of {total} correct")))
                    .child(Progress::new("summary-score").value(correct as f32 * 100. / total.max(1) as f32)),
            )
            .children(self.error.clone().map(|error| div().text_sm().text_color(cx.theme().danger).child(error)))
            .child(v_flex().children(groups));

        let next = self.has_next.then(|| {
            Button::new("next-lesson")
                .when(missed == 0, |button| button.primary())
                .when(missed > 0, |button| button.outline())
                .label("Next lesson")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(LessonEvent::OpenNext)))
        });
        let footer = footer_bar()
            .child(
                Button::new("summary-to-reading")
                    .ghost()
                    .small()
                    .icon(IconName::BookOpen)
                    .label("Lesson")
                    .on_click(cx.listener(|this, _, _, cx| this.show_reading(cx))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("start-over")
                            .outline()
                            .label("Start over")
                            .on_click(cx.listener(|this, _, window, cx| this.start_full(window, cx))),
                    )
                    .when(missed > 0, |this| {
                        this.child(
                            Button::new("retry-missed")
                                .primary()
                                .label(format!("Retry {missed} missed"))
                                .on_click(cx.listener(|this, _, window, cx| this.start_missed(window, cx))),
                        )
                    })
                    .children(next),
            );

        page(SharedString::from(format!("{}-summary{}", self.lesson.id, self.round)), body, Some(footer), cx)
    }
}

impl Render for LessonView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match (&self.step, &self.run) {
            (Step::Exercises, Some(run)) => self.render_exercises(run, cx),
            (Step::Summary, Some(run)) => self.render_summary(run, cx),
            _ => self.render_reading(cx),
        }
    }
}

/// A lesson page: `body` scrolls above `footer`, the action bar pinned below
/// it, and both keep to the lesson column.
fn page(id: impl Into<ElementId>, body: Div, footer: Option<Div>, cx: &App) -> AnyElement {
    v_flex()
        .size_full()
        .child(scroll_page(id, column(COLUMN_WIDTH, body)))
        .children(footer.map(|footer| {
            div().px_8().py_3().border_t_1().border_color(cx.theme().border).child(column(COLUMN_WIDTH, footer))
        }))
        .into_any_element()
}

/// The contents of a page's action bar: one group at each end.
fn footer_bar() -> Div {
    h_flex().justify_between().gap_4()
}

/// The inline verdict, coloured like the drills' (`ui::drills::kit::verdict`).
fn status(icon: IconName, color: Hsla, text: impl Into<SharedString>) -> Div {
    h_flex()
        .gap_2()
        .text_sm()
        .text_color(color)
        .min_w_0()
        .child(Icon::new(icon).small())
        .child(div().min_w_0().font_weight(FontWeight::MEDIUM).child(text.into()))
}

/// Keeps the line breaks of a `Lesen` text (one dialogue turn per line) as markdown hard breaks.
fn hard_breaks(text: &str) -> String {
    text.lines().map(|line| line.trim_end()).collect::<Vec<_>>().join("  \n")
}
