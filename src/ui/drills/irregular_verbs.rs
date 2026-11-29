//! Irregular verbs drill: given an infinitive, type its Präteritum (er/sie/es)
//! and Partizip II.
//!
//! Keyboard flow: Tab moves between the two fields, Enter checks, then Enter
//! goes to the next verb. After a wrong answer, ⌘Enter counts it as correct
//! ("I was right") and goes on. ⌘E reveals the English meaning before answering.

use std::sync::Once;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    kbd::Kbd,
    progress::Progress,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::content::{self, Auxiliary, IrregularVerb};
use crate::practice::Drill;
use crate::practice::check::check_form;
use crate::practice::session::{DEFAULT_SIZE, Session};
use crate::store::Store;

actions!(irregular_verbs, [ShowMeaning]);

const CONTEXT: &str = "IrregularVerbsDrill";

fn bind_keys(cx: &mut App) {
    static BOUND: Once = Once::new();
    BOUND.call_once(|| cx.bind_keys([KeyBinding::new("cmd-e", ShowMeaning, Some(CONTEXT))]));
}

enum Phase {
    Answering { meaning_shown: bool },
    Feedback(Feedback),
}

/// The checked answer for the current verb.
struct Feedback {
    praeteritum: bool,
    partizip2: bool,
    /// The learner pressed "I was right".
    overridden: bool,
    /// This was the verb's first wrong answer this session.
    first_miss: bool,
}

impl Feedback {
    fn correct(&self) -> bool {
        self.overridden || (self.praeteritum && self.partizip2)
    }
}

pub struct IrregularVerbsDrill {
    /// `None` when the session couldn't be built from the store.
    session: Option<Session>,
    phase: Phase,
    praeteritum: Entity<InputState>,
    partizip2: Entity<InputState>,
    /// Infinitives answered wrong at least once this session, in order.
    missed: Vec<String>,
    error: Option<SharedString>,
    new_session: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl IrregularVerbsDrill {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        let praeteritum = cx.new(|cx| InputState::new(window, cx));
        let partizip2 = cx.new(|cx| InputState::new(window, cx));
        let _subscriptions = [
            cx.subscribe_in(&praeteritum, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { secondary, .. } = event {
                    this.press_enter(true, *secondary, window, cx);
                }
            }),
            cx.subscribe_in(&partizip2, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { secondary, .. } = event {
                    this.press_enter(false, *secondary, window, cx);
                }
            }),
        ];

        let mut this = Self {
            session: None,
            phase: Phase::Answering { meaning_shown: false },
            praeteritum,
            partizip2,
            missed: Vec::new(),
            error: None,
            new_session: cx.focus_handle(),
            _subscriptions,
        };
        this.start_session(window, cx);
        this
    }

    fn start_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys = content::get().irregular_verbs.iter().map(|verb| verb.infinitive.clone());
        match Session::new(Drill::IrregularVerbs, keys, cx.global::<Store>(), DEFAULT_SIZE) {
            Ok(session) => {
                self.session = Some(session);
                self.error = None;
            }
            Err(err) => {
                self.session = None;
                self.error = Some(format!("Couldn’t load your progress: {err}.").into());
            }
        }
        self.missed.clear();
        self.show_current(window, cx);
    }

    /// Resets the fields for the current verb, or focuses "New session" at the end.
    fn show_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Answering { meaning_shown: false };
        for input in [&self.praeteritum, &self.partizip2] {
            input.update(cx, |input, cx| {
                input.set_readonly(false, cx);
                input.set_value("", window, cx);
            });
        }
        if self.current_verb().is_some() {
            self.praeteritum.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.new_session, cx);
        }
        cx.notify();
    }

    fn current_verb(&self) -> Option<&'static IrregularVerb> {
        let key = self.session.as_ref()?.current()?;
        content::get().irregular_verbs.iter().find(|verb| verb.infinitive == key)
    }

    fn press_enter(&mut self, from_praeteritum: bool, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        match &self.phase {
            Phase::Answering { .. } if from_praeteritum && self.partizip2.read(cx).value().trim().is_empty() => {
                self.partizip2.update(cx, |input, cx| input.focus(window, cx));
            }
            Phase::Answering { .. } => self.check(cx),
            Phase::Feedback(feedback) => {
                let overridden = secondary && !feedback.correct();
                self.next(overridden, window, cx);
            }
        }
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        let Some(verb) = self.current_verb() else { return };
        let mut feedback = Feedback {
            praeteritum: check_form(&self.praeteritum.read(cx).value(), verb.praeteritum_forms()).is_correct(),
            partizip2: check_partizip2(verb, &self.partizip2.read(cx).value()),
            overridden: false,
            first_miss: false,
        };
        if !feedback.correct() && !self.missed.contains(&verb.infinitive) {
            feedback.first_miss = true;
            self.missed.push(verb.infinitive.clone());
        }
        for input in [&self.praeteritum, &self.partizip2] {
            input.update(cx, |input, cx| input.set_readonly(true, cx));
        }
        self.phase = Phase::Feedback(feedback);
        cx.notify();
    }

    /// Records the current verb and moves on; `overridden` counts a wrong answer as correct.
    fn next(&mut self, overridden: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Feedback(feedback) = &mut self.phase else {
            return;
        };
        feedback.overridden |= overridden;
        let correct = feedback.correct();
        if overridden && feedback.first_miss {
            self.missed.pop();
        }

        let answer = format!("{} | {}", self.praeteritum.read(cx).value(), self.partizip2.read(cx).value());
        if let Some(session) = &mut self.session {
            self.error = session
                .finish_current(cx.global_mut::<Store>(), correct, &answer)
                .err()
                .map(|err| format!("Couldn’t save your answer: {err}.").into());
        }
        self.show_current(window, cx);
    }

    fn show_meaning(&mut self, _: &ShowMeaning, _: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Answering { meaning_shown } = &mut self.phase {
            *meaning_shown = true;
            cx.notify();
        }
    }

    fn render_header(&self, session: &Session, cx: &App) -> Div {
        // Wrong answers are re-queued, so progress is the share of verbs already done.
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
                    .child(format!("{} of {} correct", session.correct, session.answered)),
            )
            .child(Progress::new("irregular-verbs-progress").value(progress))
    }

    fn render_item(&self, verb: &IrregularVerb, cx: &mut Context<Self>) -> Div {
        let feedback = match &self.phase {
            Phase::Feedback(feedback) => Some(feedback),
            Phase::Answering { .. } => None,
        };
        let meaning: AnyElement = match &self.phase {
            Phase::Answering { meaning_shown: false } => h_flex()
                .child(
                    Button::new("show-meaning")
                        .text()
                        .small()
                        .tab_stop(false)
                        .label("Show meaning")
                        .child(shortcut("cmd-e"))
                        .on_click(cx.listener(|this, _, window, cx| this.show_meaning(&ShowMeaning, window, cx))),
                )
                .into_any_element(),
            _ => div().text_color(cx.theme().muted_foreground).child(verb.en.clone()).into_any_element(),
        };

        v_flex()
            .gap_6()
            .child(
                v_flex()
                    .gap_1()
                    .items_start()
                    .child(div().text_3xl().font_weight(FontWeight::SEMIBOLD).child(verb.infinitive.clone()))
                    .child(meaning),
            )
            .child(
                v_flex()
                    .gap_4()
                    .child(field(
                        "Präteritum",
                        "er/sie/es",
                        &self.praeteritum,
                        feedback.map(|f| (f.praeteritum, join_forms(verb.praeteritum_forms()))),
                        cx,
                    ))
                    .child(field(
                        "Partizip II",
                        "",
                        &self.partizip2,
                        feedback.map(|f| (f.partizip2, join_forms(verb.partizip2_forms()))),
                        cx,
                    )),
            )
            .child(match feedback {
                Some(feedback) => self.render_feedback(verb, feedback, cx),
                None => h_flex()
                    .gap_4()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(hint("tab", "Switch field"))
                    .child(hint("enter", "Check")),
            })
    }

    fn render_feedback(&self, verb: &IrregularVerb, feedback: &Feedback, cx: &mut Context<Self>) -> Div {
        let summary =
            format!("er {}, {}, {} {}", verb.present_3sg, verb.praeteritum, auxiliary(verb.auxiliary), verb.partizip2);
        v_flex()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .pt_4()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(div().font_weight(FontWeight::MEDIUM).child(summary))
                    .children(
                        verb.note
                            .clone()
                            .map(|note| div().text_sm().text_color(cx.theme().muted_foreground).child(note)),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("next")
                            .primary()
                            .label("Next")
                            .child(shortcut("enter"))
                            .on_click(cx.listener(|this, _, window, cx| this.next(false, window, cx))),
                    )
                    .when(!feedback.correct(), |row| {
                        row.child(
                            Button::new("i-was-right")
                                .label("I was right")
                                .child(shortcut("cmd-enter"))
                                .on_click(cx.listener(|this, _, window, cx| this.next(true, window, cx))),
                        )
                    }),
            )
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let verbs = content::get();
        let missed = self.missed.iter().filter_map(|key| {
            let verb = verbs.irregular_verbs.iter().find(|verb| verb.infinitive == *key)?;
            Some(
                h_flex()
                    .gap_4()
                    .child(div().w_32().font_weight(FontWeight::MEDIUM).child(verb.infinitive.clone()))
                    .child(format!("{}, {} {}", verb.praeteritum, auxiliary(verb.auxiliary), verb.partizip2)),
            )
        });
        // Wrong verbs come back until answered right, so `correct` is the number of verbs.
        let verb_count = session.correct as usize;
        let first_try = verb_count.saturating_sub(self.missed.len());

        v_flex()
            .gap_6()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Session complete"))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{first_try} of {verb_count} verbs right on the first try")),
                    ),
            )
            .when(!self.missed.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("To review"))
                        .children(missed),
                )
            })
            .child(
                h_flex().child(
                    Button::new("new-session")
                        .primary()
                        .label("New session")
                        .track_focus(&self.new_session)
                        .on_click(cx.listener(|this, _, window, cx| this.start_session(window, cx))),
                ),
            )
    }
}

impl Render for IrregularVerbsDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (&self.session, self.current_verb()) {
            (Some(session), Some(verb)) => {
                v_flex().gap_8().child(self.render_header(session, cx)).child(self.render_item(verb, cx))
            }
            (Some(session), None) => self.render_summary(session, cx),
            (None, _) => div(),
        };

        v_flex().key_context(CONTEXT).on_action(cx.listener(Self::show_meaning)).size_full().items_center().p_8().child(
            v_flex()
                .w_full()
                .max_w(px(480.))
                .gap_4()
                .children(self.error.clone().map(|err| Alert::error("irregular-verbs-error", err)))
                .child(body),
        )
    }
}

/// A labelled input; after checking, `result` holds whether it was right and the accepted forms.
fn field(
    label: &'static str,
    detail: &'static str,
    input: &Entity<InputState>,
    result: Option<(bool, String)>,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap_1p5()
        .child(
            h_flex()
                .gap_2()
                .text_sm()
                .child(div().font_weight(FontWeight::MEDIUM).child(label))
                .child(div().text_color(theme.muted_foreground).child(detail)),
        )
        .child(Input::new(input))
        .children(result.map(|(correct, forms)| {
            let (icon, color) =
                if correct { (IconName::CircleCheck, theme.success) } else { (IconName::CircleX, theme.danger) };
            h_flex()
                .gap_1p5()
                .text_sm()
                .child(Icon::new(icon).small().text_color(color))
                .child(div().text_color(color).child(if correct { "Correct" } else { "Wrong" }))
                .when(!correct, |row| row.child(div().font_weight(FontWeight::MEDIUM).child(forms)))
        }))
}

fn hint(keystroke: &'static str, label: &'static str) -> Div {
    h_flex().gap_1p5().child(shortcut(keystroke)).child(label)
}

fn shortcut(keystroke: &'static str) -> Kbd {
    Kbd::new(Keystroke::parse(keystroke).expect("valid keystroke"))
}

fn join_forms<'a>(forms: impl Iterator<Item = &'a str>) -> String {
    forms.collect::<Vec<_>>().join(" / ")
}

fn auxiliary(auxiliary: Auxiliary) -> &'static str {
    match auxiliary {
        Auxiliary::Haben => "hat",
        Auxiliary::Sein => "ist",
        Auxiliary::Both => "hat/ist",
    }
}

/// Checks a Partizip II answer. The auxiliary is optional ("gegangen" or
/// "ist gegangen"), but if given it must be the right one.
fn check_partizip2(verb: &IrregularVerb, answer: &str) -> bool {
    let answer = answer.trim();
    let (auxiliary_ok, participle) = match answer.split_once(char::is_whitespace) {
        Some((first, rest)) if matches!(first.to_lowercase().as_str(), "hat" | "ist") => {
            let first = first.to_lowercase();
            let ok = match verb.auxiliary {
                Auxiliary::Haben => first == "hat",
                Auxiliary::Sein => first == "ist",
                Auxiliary::Both => true,
            };
            (ok, rest)
        }
        _ => (true, answer),
    };
    auxiliary_ok && check_form(participle, verb.partizip2_forms()).is_correct()
}
