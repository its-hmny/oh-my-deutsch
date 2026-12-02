//! Irregular verbs drill: given an infinitive, type its Präteritum (er/sie/es)
//! and Partizip II.
//!
//! Keyboard flow: Tab moves between the two fields, Enter checks, then Enter
//! goes to the next verb. After a wrong answer, ⌘Enter counts it as correct
//! ("I was right") and goes on. ⌘E reveals the hint (the English meaning)
//! before answering.

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::kit::{self, Outcome};
use super::{NewSession, RevealHint};
use crate::content::{self, Auxiliary, IrregularVerb};
use crate::practice::Drill;
use crate::practice::check::check_form;
use crate::practice::session::Session;
use crate::practice::setup::{Catalog, CatalogItem, Setup};
use crate::store::{Attempt, Parts, Store};

const CONTEXT: &str = "IrregularVerbsDrill";

enum Phase {
    Answering {
        hint_shown: bool,
    },
    /// Whether each field was right, plus what's recorded for Progress.
    Feedback {
        praeteritum: bool,
        partizip2: bool,
        parts: Parts,
        hinted: bool,
    },
}

/// The drill's items for its setup: every verb, by level only.
pub(super) fn catalog() -> Catalog {
    let items = content::get()
        .irregular_verbs
        .iter()
        .map(|verb| CatalogItem { key: verb.infinitive.clone(), level: verb.level, facets: Vec::new() })
        .collect();
    Catalog { items, facets: Vec::new() }
}

pub struct IrregularVerbsDrill {
    setup: Setup,
    focus_handle: FocusHandle,
    session: Option<Session>,
    phase: Phase,
    praeteritum: Entity<InputState>,
    partizip2: Entity<InputState>,
    error: Option<SharedString>,
    _subscriptions: [Subscription; 2],
}

impl IrregularVerbsDrill {
    /// A drill drawing its sessions from the items that match `setup`.
    pub fn new(setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            setup,
            focus_handle: cx.focus_handle(),
            session: None,
            phase: Phase::Answering { hint_shown: false },
            praeteritum,
            partizip2,
            error: None,
            _subscriptions,
        };
        this.start_session(window, cx);
        this
    }

    fn start_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys = self.setup.keys(&catalog());
        match Session::new(Drill::IrregularVerbs, keys, cx.global::<Store>(), self.setup.length) {
            Ok(mut session) => {
                if let Some(key) = super::take_pinned(Drill::IrregularVerbs, cx) {
                    session.put_first(&key);
                }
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

    /// Resets the fields for the current verb, or focuses the view once the session is over.
    fn show_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Answering { hint_shown: false };
        for input in [&self.praeteritum, &self.partizip2] {
            input.update(cx, |input, cx| {
                input.set_readonly(false, cx);
                input.set_value("", window, cx);
            });
        }
        if self.current_verb().is_some() {
            self.praeteritum.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    fn current_verb(&self) -> Option<&'static IrregularVerb> {
        content::get().irregular_verb(self.session.as_ref()?.current()?)
    }

    fn press_enter(&mut self, from_praeteritum: bool, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Answering { .. } if from_praeteritum && self.partizip2.read(cx).value().trim().is_empty() => {
                self.partizip2.update(cx, |input, cx| input.focus(window, cx));
            }
            Phase::Answering { .. } => self.check(cx),
            Phase::Feedback { praeteritum, partizip2, .. } => {
                self.next(secondary || (praeteritum && partizip2), window, cx)
            }
        }
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        let (Some(verb), &Phase::Answering { hint_shown }) = (self.current_verb(), &self.phase) else { return };
        let praeteritum = check_form(&self.praeteritum.read(cx).value(), verb.praeteritum_forms()).is_correct();
        let (participle, auxiliary) = check_partizip2(verb, &self.partizip2.read(cx).value());
        self.phase = Phase::Feedback {
            praeteritum,
            partizip2: participle && auxiliary != Some(false),
            parts: Parts { praeteritum, partizip2: participle, auxiliary },
            hinted: hint_shown,
        };
        for input in [&self.praeteritum, &self.partizip2] {
            input.update(cx, |input, cx| input.set_readonly(true, cx));
        }
        cx.notify();
    }

    /// Records the current verb with its final outcome and moves on.
    fn next(&mut self, correct: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Feedback { parts, hinted, .. } = self.phase else { return };
        let answer = format!("{} | {}", self.praeteritum.read(cx).value(), self.partizip2.read(cx).value());
        // "I was right" vouches for every part.
        let parts = if correct {
            Parts { praeteritum: true, partizip2: true, auxiliary: parts.auxiliary.map(|_| true) }
        } else {
            parts
        };
        let attempt = Attempt { correct, answer: &answer, hinted, parts: Some(parts), ..Default::default() };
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

    fn on_new_session(&mut self, _: &NewSession, window: &mut Window, cx: &mut Context<Self>) {
        if self.current_verb().is_none() {
            self.start_session(window, cx);
        }
    }

    fn render_item(&self, session: &Session, verb: &IrregularVerb, cx: &mut Context<Self>) -> Div {
        let (hint, results) = match self.phase {
            Phase::Answering { hint_shown } => {
                let reveal = cx.listener(|this, _, window, cx| this.reveal_hint(&RevealHint, window, cx));
                (Some(kit::hint(hint_shown, verb.en.clone(), reveal, cx)), None)
            }
            Phase::Feedback { praeteritum, partizip2, .. } => (None, Some((praeteritum, partizip2))),
        };

        v_flex()
            .gap_6()
            .child(kit::header("irregular-verbs", session, cx))
            .child(kit::prompt(verb.infinitive.clone(), verb.level, div().children(hint)))
            .child(
                v_flex()
                    .gap_4()
                    .child(field("Präteritum", "er/sie/es", &self.praeteritum, results.map(|r| r.0), cx))
                    .child(field("Partizip II", "", &self.partizip2, results.map(|r| r.1), cx)),
            )
            .children(results.map(|(praeteritum, partizip2)| self.render_feedback(verb, praeteritum && partizip2, cx)))
    }

    fn render_feedback(&self, verb: &IrregularVerb, correct: bool, cx: &mut Context<Self>) -> Div {
        let forms = format!(
            "er {}, {}, {} {}",
            verb.present_3sg,
            join_forms(verb.praeteritum_forms()),
            auxiliary(verb.auxiliary),
            join_forms(verb.partizip2_forms())
        );
        let details = kit::details(cx)
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(verb.infinitive.clone()))
            .child(kit::detail("Forms", forms, cx))
            .child(kit::detail("English", verb.en.clone(), cx))
            .children(verb.note.clone().map(|note| kit::detail("Note", note, cx)));

        let outcome = if correct { Outcome::Correct } else { Outcome::Wrong };
        let next = cx.listener(move |this, _, window, cx| this.next(correct, window, cx));
        let override_ = (!correct).then(|| cx.listener(|this, _, window, cx| this.next(true, window, cx)));
        v_flex().gap_4().child(kit::verdict(&outcome, cx)).child(details).child(kit::actions(next, override_))
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let review = session
            .missed()
            .iter()
            .filter_map(|key| content::get().irregular_verb(key))
            .map(|verb| {
                let forms = format!("{}, {} {}", verb.praeteritum, auxiliary(verb.auxiliary), verb.partizip2);
                (verb.infinitive.clone(), forms)
            })
            .collect();
        let new_session = cx.listener(|this, _, window, cx| this.start_session(window, cx));
        kit::summary(Drill::IrregularVerbs, session, review, new_session, cx)
    }
}

impl Render for IrregularVerbsDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (self.session.as_ref(), self.current_verb()) {
            (Some(session), Some(verb)) => self.render_item(session, verb, cx),
            (Some(session), None) => self.render_summary(session, cx),
            (None, _) => div(),
        };

        div()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::reveal_hint))
            .on_action(cx.listener(Self::on_new_session))
            .child(kit::frame("irregular-verbs", self.error.clone(), body))
    }
}

/// A labelled input; after checking, `correct` says whether the field was right.
fn field(
    label: &'static str,
    detail: &'static str,
    input: &Entity<InputState>,
    correct: Option<bool>,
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
                .child(div().text_color(theme.muted_foreground).child(detail))
                .when_some(correct, |row, correct| {
                    let (icon, color) = if correct {
                        (IconName::CircleCheck, theme.success)
                    } else {
                        (IconName::CircleX, theme.danger)
                    };
                    row.child(Icon::new(icon).small().text_color(color))
                }),
        )
        .child(Input::new(input).large())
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

/// Checks a Partizip II answer: whether the participle is right, and whether
/// the auxiliary is, if one was given. The auxiliary is optional ("gegangen" or
/// "ist gegangen"), but if given it must be the right one.
fn check_partizip2(verb: &IrregularVerb, answer: &str) -> (bool, Option<bool>) {
    let answer = answer.trim();
    let (auxiliary_ok, participle) = match answer.split_once(char::is_whitespace) {
        Some((first, rest)) if matches!(first.to_lowercase().as_str(), "hat" | "ist") => {
            let first = first.to_lowercase();
            let ok = match verb.auxiliary {
                Auxiliary::Haben => first == "hat",
                Auxiliary::Sein => first == "ist",
                Auxiliary::Both => true,
            };
            (Some(ok), rest)
        }
        _ => (None, answer),
    };
    (check_form(participle, verb.partizip2_forms()).is_correct(), auxiliary_ok)
}
