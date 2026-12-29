//! Lesson review (Wiederholung): single exercise items from the lessons done,
//! mixed across lessons and types. See `docs/design/lesson-review.md`.
//!
//! Each item is shown with its group's context (type, instructions, a Lesen
//! text) and answered as in the lesson: typed, picked, or a whole Zuordnen
//! board. The lesson checker (`practice::lesson::Run`) judges it.
//!
//! Keyboard: type and Enter to check, or `1`–`4` to pick an option; Enter goes
//! on to the next item. On a wrong typed answer, ⌘Enter (or "I was right")
//! counts it as correct. ⌘E reveals the hint before answering.
//!
//! The same view runs the warm-up review offered when opening a new lesson
//! after a break: then the summary's button goes back to the lesson.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    tag::Tag,
    text::TextView,
    v_flex,
};
use gpui_kit::*;

use super::kit::{self, Outcome, kbd};
use super::{NewSession, RevealHint};
use crate::content::lessons::{ExerciseKind, Item};
use crate::content::review::{self as content_review, ReviewItem};
use crate::content::{self};
use crate::practice::Drill;
use crate::practice::lesson::{Answer, Run, gap_count};
use crate::practice::review;
use crate::practice::session::Session;
use crate::practice::setup::{Catalog, Setup};
use crate::store::{Attempt, Store};

actions!(lesson_review_drill, [PickFirst, PickSecond, PickThird, PickFourth]);

const CONTEXT: &str = "LessonReviewDrill";

/// Registers the drill's key bindings; called once at startup via [`super::init`].
pub(super) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("1", PickFirst, Some(CONTEXT)),
        KeyBinding::new("2", PickSecond, Some(CONTEXT)),
        KeyBinding::new("3", PickThird, Some(CONTEXT)),
        KeyBinding::new("4", PickFourth, Some(CONTEXT)),
    ]);
}

/// The option keys, in order.
const PICK_KEYS: [&str; 4] = ["1", "2", "3", "4"];

/// The drill's items for its setup: the items of the lessons with a run.
pub(super) fn catalog(store: &Store) -> Catalog {
    review::catalog_for(store)
}

/// Emitted by a warm-up review when the learner goes on to the lesson.
pub struct ContinueToLesson;

enum Phase {
    Answering { hint_shown: bool },
    Feedback { answer: String, hinted: bool },
}

pub struct LessonReviewDrill {
    setup: Setup,
    /// A warm-up before a lesson: one session, then back to the lesson.
    warm_up: bool,
    input: Entity<InputState>,
    focus_handle: FocusHandle,
    session: Option<Session>,
    /// The current item and its one-item run, which checks the answer.
    current: Option<(&'static ReviewItem, Run<'static>)>,
    phase: Phase,
    error: Option<SharedString>,
    _input_subscription: Subscription,
}

impl EventEmitter<ContinueToLesson> for LessonReviewDrill {}

impl LessonReviewDrill {
    /// A drill session drawn from the items that match `setup`.
    pub fn new(setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(setup, false, window, cx)
    }

    /// The warm-up review offered before a new lesson after a break.
    pub fn warm_up(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(review::warm_up_setup(), true, window, cx)
    }

    fn build(setup: Setup, warm_up: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Your answer"));
        let input_subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { secondary, .. } = event {
                this.on_enter(*secondary, window, cx);
            }
        });
        let mut this = Self {
            setup,
            warm_up,
            input,
            focus_handle: cx.focus_handle(),
            session: None,
            current: None,
            phase: Phase::Answering { hint_shown: false },
            error: None,
            _input_subscription: input_subscription,
        };
        this.start_session(window, cx);
        this
    }

    fn start_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match review::session(cx.global::<Store>(), &self.setup) {
            Ok(session) => {
                self.session = Some(session);
                self.error = None;
            }
            Err(err) => {
                self.session = None;
                self.error = Some(format!("Couldn't load your progress: {err}").into());
            }
        }
        self.show_current(window, cx);
    }

    /// Sets up the session's current item, or focuses the view once the session is over.
    fn show_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = content::get();
        self.phase = Phase::Answering { hint_shown: false };
        self.current = self
            .session
            .as_ref()
            .and_then(Session::current)
            .and_then(|key| content.review_item(key))
            .map(|item| (item, Run::review(item.group(&content.units), item.items(&content.units))));

        let typed = self.current.as_ref().and_then(|(_, run)| match run.groups[0].items[0].item {
            item @ Item::Typed { .. } => Some(item),
            _ => None,
        });
        match typed {
            Some(item) => {
                let placeholder = if gap_count(item) > 1 { "Answers, separated by commas" } else { "Your answer" };
                self.input.update(cx, |input, cx| {
                    input.set_value("", window, cx);
                    input.set_placeholder(placeholder, window, cx);
                    input.set_readonly(false, cx);
                    input.focus(window, cx);
                });
            }
            None => window.focus(&self.focus_handle, cx),
        }
        cx.notify();
    }

    fn on_enter(&mut self, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        match &self.phase {
            Phase::Answering { .. } => self.check_typed(cx),
            Phase::Feedback { .. } => {
                let correct = self.is_correct() || secondary;
                self.advance(correct, window, cx);
            }
        }
    }

    fn is_correct(&self) -> bool {
        self.current.as_ref().is_some_and(|(_, run)| run.correct() == run.total())
    }

    fn hinted(&self) -> bool {
        matches!(self.phase, Phase::Answering { hint_shown: true })
    }

    fn check_typed(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        let hinted = self.hinted();
        let Some((_, run)) = &mut self.current else { return };
        if run.check_typed(0, 0, &text) {
            self.input.update(cx, |input, cx| input.set_readonly(true, cx));
            self.phase = Phase::Feedback { answer: text, hinted };
            cx.notify();
        }
    }

    fn pick(&mut self, option: usize, window: &mut Window, cx: &mut Context<Self>) {
        let hinted = self.hinted();
        let Phase::Answering { .. } = self.phase else { return };
        let Some((_, run)) = &mut self.current else { return };
        let label = match run.groups[0].items[0].item {
            Item::Choice { options, .. } => options.get(option).cloned(),
            Item::TrueFalse { .. } => ["richtig", "falsch"].get(option).map(|label| label.to_string()),
            _ => None,
        };
        let Some(label) = label else { return };
        run.pick(0, 0, option);
        self.phase = Phase::Feedback { answer: label, hinted };
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn select_left(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some((_, run)) = &mut self.current {
            run.select_left(0, index);
            cx.notify();
        }
    }

    fn select_right(&mut self, index: usize, cx: &mut Context<Self>) {
        let hinted = self.hinted();
        let Some((_, run)) = &mut self.current else { return };
        run.select_right(0, index);
        if run.groups[0].is_complete() {
            // What went wrong: the pairs matched only after a wrong guess.
            let missed: Vec<&str> = run.groups[0]
                .items
                .iter()
                .filter(|item| !item.is_correct())
                .filter_map(|item| match item.item {
                    Item::Pair { left, .. } => Some(left.as_str()),
                    _ => None,
                })
                .collect();
            let answer = if missed.is_empty() { String::new() } else { format!("missed {}", missed.join(", ")) };
            self.phase = Phase::Feedback { answer, hinted };
        }
        cx.notify();
    }

    /// Records the shown item with its final outcome and moves to the next one.
    fn advance(&mut self, correct: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Feedback { answer, hinted } = &self.phase else { return };
        let attempt = Attempt { correct, answer, hinted: *hinted, ..Default::default() };
        if let Some(session) = &mut self.session
            && let Err(err) = session.finish_current(cx.global_mut::<Store>(), attempt)
        {
            self.error = Some(format!("Couldn't save your answer: {err}").into());
        }
        self.show_current(window, cx);
    }

    fn reveal_hint(&mut self, _: &RevealHint, _: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Answering { hint_shown } = &mut self.phase {
            *hint_shown = true;
            cx.notify();
        }
    }

    /// Enter outside the text field: on to the next item, or, once the session is over, a new
    /// session (or back to the lesson after a warm-up).
    fn on_new_session(&mut self, _: &NewSession, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.phase, &self.current) {
            (Phase::Feedback { .. }, Some(_)) => {
                let correct = self.is_correct();
                self.advance(correct, window, cx);
            }
            (_, None) if self.warm_up => cx.emit(ContinueToLesson),
            (_, None) => self.start_session(window, cx),
            _ => {}
        }
    }

    fn render_item(&self, session: &Session, item: &ReviewItem, run: &Run, cx: &mut Context<Self>) -> Div {
        let content = content::get();
        let theme = cx.theme();
        let group = item.group(&content.units);
        let lesson = item.lesson(&content.units);
        let instructions = match group.kind {
            ExerciseKind::Konjugiere => format!("Conjugate {}", group.instructions),
            _ => group.instructions.clone(),
        };
        let context = h_flex()
            .gap_2()
            .items_center()
            .child(Tag::secondary().small().child(group.kind.name()))
            .child(div().text_sm().text_color(theme.muted_foreground).child(instructions))
            .child(Tag::secondary().small().outline().child(lesson.level.as_str()));

        let reading = group.text.as_ref().map(|text| {
            div()
                .p_4()
                .rounded(theme.radius)
                .bg(theme.muted)
                .child(TextView::markdown(SharedString::from(format!("review-text-{}", item.key)), hard_breaks(text)))
        });

        let hint = match &self.phase {
            Phase::Answering { hint_shown } => {
                let reveal = cx.listener(|this, _, window, cx| this.reveal_hint(&RevealHint, window, cx));
                Some(kit::hint(*hint_shown, review::hint(item), reveal, cx))
            }
            Phase::Feedback { .. } => None,
        };

        let answer: AnyElement = match run.groups[0].items[0].item {
            Item::Typed { prompt, hint, .. } => {
                let prompt = h_flex()
                    .flex_wrap()
                    .gap_x_2()
                    .items_baseline()
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(prompt.clone()))
                    .children(hint.as_ref().map(|hint| {
                        div().text_color(theme.muted_foreground).child(TextView::markdown(
                            SharedString::from(format!("review-hint-{}", item.key)),
                            format!("({hint})"),
                        ))
                    }));
                v_flex().gap_4().child(prompt).child(Input::new(&self.input).large()).into_any_element()
            }
            Item::Choice { prompt, .. } | Item::TrueFalse { prompt, .. } => v_flex()
                .gap_4()
                .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(prompt.clone()))
                .child(self.render_options(run, cx))
                .into_any_element(),
            Item::Pair { .. } => self.render_matching(run, cx).into_any_element(),
        };

        v_flex()
            .gap_6()
            .child(kit::header("lesson-review", session, cx))
            .child(
                v_flex().gap_3().child(context).children(reading).child(answer).child(div().min_h_8().children(hint)),
            )
            .children(match &self.phase {
                Phase::Feedback { answer, .. } => Some(self.render_feedback(item, run, answer, cx)),
                Phase::Answering { .. } => None,
            })
    }

    /// A choice's options, or richtig / falsch, each with its key; after a pick the right one is marked.
    fn render_options(&self, run: &Run, cx: &mut Context<Self>) -> Div {
        let run_item = &run.groups[0].items[0];
        let (options, correct): (Vec<&str>, usize) = match run_item.item {
            Item::Choice { options, correct, .. } => (options.iter().map(String::as_str).collect(), *correct),
            Item::TrueFalse { answer, .. } => (vec!["richtig", "falsch"], if *answer { 0 } else { 1 }),
            _ => unreachable!("only choice items have options"),
        };
        let picked = match run_item.answer {
            Answer::Picked { option } => Some(option),
            _ => None,
        };
        h_flex().flex_wrap().gap_2().children(options.into_iter().enumerate().map(|(o, option)| {
            let button = Button::new(("review-option", o)).tab_stop(false).label(option.to_string());
            let button = match PICK_KEYS.get(o) {
                Some(key) if picked.is_none() => button.child(kbd(key)),
                _ => button,
            };
            match picked {
                None => button.outline().on_click(cx.listener(move |this, _, window, cx| this.pick(o, window, cx))),
                Some(p) if p == o && o == correct => button.success(),
                Some(p) if p == o => button.danger(),
                Some(_) if o == correct => button.success().outline(),
                Some(_) => button.outline().disabled(true),
            }
        }))
    }

    /// A Zuordnen group's board: a word on the left, then its match on the right.
    fn render_matching(&self, run: &Run, cx: &mut Context<Self>) -> Div {
        let group = &run.groups[0];
        let matching = group.matching.as_ref().expect("Zuordnen groups have a board");
        let wrong = matching.wrong;
        let pair_state = |index: usize| match group.items[index].answer {
            Answer::Matched { missed } => Some(missed),
            _ => None,
        };
        let colored = |button: Button, missed: bool| if missed { button.warning() } else { button.success() };

        let left = group.items.iter().enumerate().map(|(index, item)| {
            let Item::Pair { left, .. } = item.item else { unreachable!("Zuordnen items are pairs") };
            let button = Button::new(("review-left", index)).tab_stop(false).label(left.clone()).w_full();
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
            button.on_click(cx.listener(move |this, _, _, cx| this.select_left(index, cx)))
        });
        let right = matching.right_order.iter().map(|&index| {
            let Item::Pair { right, .. } = group.items[index].item else { unreachable!("Zuordnen items are pairs") };
            let button = Button::new(("review-right", index)).tab_stop(false).label(right.clone()).w_full();
            if let Some(missed) = pair_state(index) {
                return colored(button, missed);
            }
            let button = if wrong.is_some_and(|(_, r)| r == index) {
                button.danger()
            } else {
                button.outline().disabled(matching.selected.is_none())
            };
            button.on_click(cx.listener(move |this, _, _, cx| this.select_right(index, cx)))
        });

        let status = if group.is_complete() {
            "All pairs matched."
        } else if matching.selected.is_some() {
            "Now pick its match on the right."
        } else {
            "Pick a word on the left, then its match on the right."
        };
        v_flex().gap_3().child(div().text_sm().text_color(cx.theme().muted_foreground).child(status)).child(
            h_flex()
                .items_start()
                .gap_4()
                .child(v_flex().flex_1().min_w_0().gap_2().children(left))
                .child(v_flex().flex_1().min_w_0().gap_2().children(right)),
        )
    }

    fn render_feedback(&self, item: &ReviewItem, run: &Run, answer: &str, cx: &mut Context<Self>) -> Div {
        let content = content::get();
        let muted = cx.theme().muted_foreground;
        let correct = run.correct() == run.total();
        let outcome = if correct { Outcome::Correct } else { Outcome::Wrong };
        let typed = matches!(run.groups[0].items[0].item, Item::Typed { .. });

        let solution = match run.groups[0].items[0].item {
            Item::Typed { accepted, .. } => {
                let mut rows = vec![kit::detail(
                    "Answer",
                    div().text_lg().font_weight(FontWeight::SEMIBOLD).child(accepted[0].clone()),
                    cx,
                )];
                if accepted.len() > 1 {
                    rows.push(kit::detail("Also accepted", accepted[1..].join(" · "), cx));
                }
                if !correct {
                    rows.push(kit::detail("You wrote", answer.to_string(), cx));
                }
                rows
            }
            Item::Pair { .. } => {
                let pairs = run.groups[0].items.iter().filter_map(|run_item| match run_item.item {
                    Item::Pair { left, right } => Some(
                        h_flex()
                            .gap_2()
                            .child(div().font_weight(FontWeight::MEDIUM).child(left.clone()))
                            .child(div().text_color(muted).child("="))
                            .child(right.clone()),
                    ),
                    _ => None,
                });
                vec![kit::detail("Pairs", v_flex().gap_1().children(pairs), cx)]
            }
            _ => vec![kit::detail(
                "Answer",
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(content_review::answer_text(item, &content.units)),
                cx,
            )],
        };

        let lesson = item.lesson(&content.units);
        let unit = item.unit(&content.units);
        let unit_number = unit.id.split('-').next().unwrap_or_default();
        let details = kit::details(cx).children(solution).child(kit::detail(
            "Lesson",
            div().text_sm().text_color(muted).child(format!(
                "{} · Unit {unit_number} · {}",
                lesson.title,
                lesson.level.as_str()
            )),
            cx,
        ));

        let next = cx.listener(move |this, _, window, cx| this.advance(correct, window, cx));
        let override_ = (typed && !correct).then(|| cx.listener(|this, _, window, cx| this.advance(true, window, cx)));
        v_flex().gap_4().child(kit::verdict(&outcome, cx)).child(details).child(kit::actions(next, override_))
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let content = content::get();
        let review = session
            .missed()
            .iter()
            .filter_map(|key| content.review_item(key))
            .map(|item| {
                (content_review::prompt_text(item, &content.units), content_review::answer_text(item, &content.units))
            })
            .collect();
        if !self.warm_up {
            let new_session = cx.listener(|this, _, window, cx| this.start_session(window, cx));
            return kit::summary(Drill::LessonReview, session, review, new_session, cx);
        }
        let actions = h_flex().justify_end().child(
            Button::new("continue-to-lesson")
                .primary()
                .tab_stop(false)
                .icon(IconName::BookOpen)
                .label("Continue to the lesson")
                .child(kbd("enter"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ContinueToLesson))),
        );
        kit::summary_with(Drill::LessonReview, session, review, actions, cx)
    }
}

impl Render for LessonReviewDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (self.session.as_ref(), self.current.as_ref()) {
            (Some(session), Some((item, run))) => self.render_item(session, item, run, cx),
            (Some(session), None) => self.render_summary(session, cx),
            (None, _) => div(),
        };

        div()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::reveal_hint))
            .on_action(cx.listener(Self::on_new_session))
            .on_action(cx.listener(|this, _: &PickFirst, window, cx| this.pick(0, window, cx)))
            .on_action(cx.listener(|this, _: &PickSecond, window, cx| this.pick(1, window, cx)))
            .on_action(cx.listener(|this, _: &PickThird, window, cx| this.pick(2, window, cx)))
            .on_action(cx.listener(|this, _: &PickFourth, window, cx| this.pick(3, window, cx)))
            .child(kit::frame("lesson-review", self.error.clone(), body))
    }
}

/// Keeps the line breaks of a `Lesen` text (one dialogue turn per line) as Markdown hard
/// breaks, as the lesson does.
fn hard_breaks(text: &str) -> String {
    text.lines().map(str::trim_end).collect::<Vec<_>>().join("  \n")
}
