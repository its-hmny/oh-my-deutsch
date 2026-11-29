//! Prefix verbs → meaning: the learner sees a German prefix verb and types its English meaning.
//!
//! Keyboard flow: type, Enter to check, Enter for the next verb. On a wrong
//! answer, Cmd+Enter (or "I was right") counts it as correct and moves on.
//! Cmd+E reveals the example sentence before answering.

use std::sync::Once;

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    kbd::Kbd,
    tag::Tag,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::content::{self, PrefixVerb};
use crate::practice::Drill;
use crate::practice::check::{self, Verdict};
use crate::practice::session::{DEFAULT_SIZE, Session};
use crate::store::Store;

const CONTEXT: &str = "PrefixVerbsDrill";

actions!(prefix_verbs_drill, [ShowExample, NewSession]);

fn bind_keys(cx: &mut App) {
    static BIND: Once = Once::new();
    BIND.call_once(|| {
        cx.bind_keys([
            KeyBinding::new("cmd-e", ShowExample, Some(CONTEXT)),
            // Only reached on the summary screen: while the input is focused, its own Enter binding wins.
            KeyBinding::new("enter", NewSession, Some(CONTEXT)),
        ])
    });
}

fn find_verb(key: &str) -> Option<&'static PrefixVerb> {
    content::get().prefix_verbs.iter().find(|verb| verb.verb == key)
}

fn new_session(cx: &App) -> Result<Session, SharedString> {
    let keys = content::get().prefix_verbs.iter().map(|verb| verb.verb.clone());
    Session::new(Drill::PrefixVerbs, keys, cx.global::<Store>(), DEFAULT_SIZE)
        .map_err(|err| format!("Couldn't load your progress: {err}").into())
}

enum Phase {
    Answering,
    Feedback { answer: String, verdict: Verdict },
}

pub struct PrefixVerbsDrill {
    input: Entity<InputState>,
    focus_handle: FocusHandle,
    session: Result<Session, SharedString>,
    phase: Phase,
    example_revealed: bool,
    /// Verbs answered wrong at least once this session, in order.
    missed: Vec<String>,
    _input_subscription: Subscription,
}

impl PrefixVerbsDrill {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type the English meaning…"));
        let input_subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { secondary, .. } = event {
                this.on_enter(*secondary, window, cx);
            }
        });
        input.update(cx, |input, cx| input.focus(window, cx));

        Self {
            input,
            focus_handle: cx.focus_handle(),
            session: new_session(cx),
            phase: Phase::Answering,
            example_revealed: false,
            missed: Vec::new(),
            _input_subscription: input_subscription,
        }
    }

    fn current_verb(&self) -> Option<&'static PrefixVerb> {
        self.session.as_ref().ok()?.current().and_then(find_verb)
    }

    fn on_enter(&mut self, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        match &self.phase {
            Phase::Answering => self.submit(window, cx),
            Phase::Feedback { verdict: Verdict::Wrong, .. } if secondary => self.advance(true, window, cx),
            Phase::Feedback { verdict, .. } => {
                let correct = verdict.is_correct();
                self.advance(correct, window, cx)
            }
        }
    }

    fn submit(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(verb) = self.current_verb() else { return };
        let answer = self.input.read(cx).value().trim().to_string();
        if answer.is_empty() {
            return;
        }

        let verdict = check::check_meaning(&answer, verb.meanings.iter().map(String::as_str));
        self.input.update(cx, |input, cx| input.set_readonly(true, cx));
        self.phase = Phase::Feedback { answer, verdict };
        cx.notify();
    }

    /// Records the shown item with its final outcome and moves to the next one.
    fn advance(&mut self, correct: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Feedback { answer, .. } = std::mem::replace(&mut self.phase, Phase::Answering) else {
            return;
        };
        let Ok(session) = &mut self.session else { return };

        if !correct
            && let Some(key) = session.current()
            && !self.missed.iter().any(|missed| missed == key)
        {
            self.missed.push(key.to_string());
        }
        if let Err(err) = session.finish_current(cx.global_mut::<Store>(), correct, &answer) {
            self.session = Err(format!("Couldn't save your answer: {err}").into());
        }

        self.reset_input(window, cx);
        cx.notify();
    }

    fn start_new_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session = new_session(cx);
        self.phase = Phase::Answering;
        self.missed.clear();
        self.reset_input(window, cx);
        cx.notify();
    }

    /// Clears the input and focuses it, or focuses the view itself once the session is over.
    fn reset_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.example_revealed = false;
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_readonly(false, cx);
        });
        if self.current_verb().is_some() {
            self.input.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.focus_handle, cx);
        }
    }

    fn show_example(&mut self, _: &ShowExample, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.phase, Phase::Answering) {
            self.example_revealed = true;
            cx.notify();
        }
    }

    fn on_new_session(&mut self, _: &NewSession, window: &mut Window, cx: &mut Context<Self>) {
        if self.current_verb().is_none() {
            self.start_new_session(window, cx);
        }
    }

    fn render_item(&self, session: &Session, verb: &PrefixVerb, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;

        let progress = h_flex()
            .justify_between()
            .text_sm()
            .text_color(muted)
            .child(format!("{} left", session.remaining()))
            .child(format!("{} / {} correct", session.correct, session.answered));

        let prompt = h_flex()
            .gap_3()
            .items_center()
            .child(div().text_3xl().font_weight(FontWeight::SEMIBOLD).child(verb.verb.clone()))
            .child(Tag::secondary().small().child(format!("{:?}", verb.level)));

        let hint = match &self.phase {
            Phase::Answering if self.example_revealed => {
                Some(div().text_color(muted).italic().child(verb.example_de.clone()).into_any_element())
            }
            Phase::Answering => Some(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("show-example")
                            .ghost()
                            .small()
                            .icon(IconName::Eye)
                            .label("Show example")
                            .on_click(cx.listener(|this, _, window, cx| this.show_example(&ShowExample, window, cx))),
                    )
                    .child(kbd("cmd-e"))
                    .into_any_element(),
            ),
            Phase::Feedback { .. } => None,
        };

        v_flex().gap_4().child(progress).child(prompt).children(hint).child(Input::new(&self.input).large()).when_some(
            match &self.phase {
                Phase::Feedback { answer, verdict } => Some((answer, verdict)),
                Phase::Answering => None,
            },
            |this, (answer, verdict)| this.child(self.render_feedback(verb, answer, verdict, cx)),
        )
    }

    fn render_feedback(&self, verb: &PrefixVerb, answer: &str, verdict: &Verdict, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (icon, color, title, detail) = match verdict {
            Verdict::Correct => (IconName::CircleCheck, theme.success, "Correct", None),
            Verdict::Close { expected } => (
                IconName::CircleCheck,
                theme.warning,
                "Almost: accepted with a typo",
                Some(format!("You typed “{answer}”, expected “{expected}”.")),
            ),
            Verdict::Wrong => (IconName::CircleX, theme.danger, "Not quite", None),
        };

        let verdict_line = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_color(color)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Icon::new(icon))
                    .child(title),
            )
            .children(detail.map(|detail| div().text_sm().child(detail)));

        let separability = Tag::secondary().outline().child(if verb.separable { "trennbar" } else { "untrennbar" });
        let details = v_flex()
            .gap_3()
            .p_4()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .child(h_flex().gap_2().items_center().child(separability.small()).child(
                div().text_sm().text_color(theme.muted_foreground).child(format!("{} + {}", verb.prefix, verb.base)),
            ))
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().text_color(theme.muted_foreground).child("Meanings"))
                    .child(verb.meanings.join(", ")),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(div().italic().child(verb.example_de.clone()))
                    .child(div().text_sm().text_color(theme.muted_foreground).child(verb.example_en.clone())),
            );

        let wrong = matches!(verdict, Verdict::Wrong);
        let actions = h_flex()
            .gap_4()
            .justify_end()
            .when(wrong, |this| {
                this.child(
                    h_flex().gap_2().child(kbd("cmd-enter")).child(
                        Button::new("override")
                            .outline()
                            .label("I was right")
                            .on_click(cx.listener(|this, _, window, cx| this.advance(true, window, cx))),
                    ),
                )
            })
            .child(
                h_flex().gap_2().child(kbd("enter")).child(
                    Button::new("next")
                        .primary()
                        .label("Next")
                        .on_click(cx.listener(move |this, _, window, cx| this.advance(!wrong, window, cx))),
                ),
            );

        v_flex().gap_4().child(verdict_line).child(details).child(actions)
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        // Wrong items are re-queued until answered right, so `correct` is the number of verbs practiced.
        let verbs = session.correct;
        let first_try = (verbs as usize).saturating_sub(self.missed.len());
        let summary = match (session.correct * 100).checked_div(session.answered) {
            None => "Nothing to practice right now.".to_string(),
            Some(accuracy) => {
                format!("{verbs} verbs, {first_try} right on the first try. {accuracy}% of your answers were correct.")
            }
        };

        let missed = (!self.missed.is_empty()).then(|| {
            v_flex().gap_2().child(div().text_sm().text_color(muted).child("To review")).children(
                self.missed.iter().filter_map(|key| find_verb(key)).map(|verb| {
                    h_flex()
                        .gap_3()
                        .child(div().w(px(180.)).font_weight(FontWeight::MEDIUM).child(verb.verb.clone()))
                        .child(div().text_color(muted).child(verb.meanings.join(", ")))
                }),
            )
        });

        v_flex()
            .gap_4()
            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Session complete"))
            .child(summary)
            .children(missed)
            .child(
                h_flex().gap_2().justify_end().child(kbd("enter")).child(
                    Button::new("new-session")
                        .primary()
                        .label("New session")
                        .on_click(cx.listener(|this, _, window, cx| this.start_new_session(window, cx))),
                ),
            )
    }
}

fn kbd(keystroke: &'static str) -> Kbd {
    Kbd::new(Keystroke::parse(keystroke).expect("valid keystroke"))
}

impl Render for PrefixVerbsDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.session {
            Err(message) => div().text_color(cx.theme().danger).child(message.clone()),
            Ok(session) => match session.current().and_then(find_verb) {
                Some(verb) => self.render_item(session, verb, cx),
                None => self.render_summary(session, cx),
            },
        };

        v_flex()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::show_example))
            .on_action(cx.listener(Self::on_new_session))
            .size_full()
            .items_center()
            .p_8()
            .child(body.w_full().max_w(px(560.)))
    }
}
