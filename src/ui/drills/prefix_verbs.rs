//! Prefix verbs → meaning: the learner sees a German prefix verb and types its English meaning.
//!
//! Keyboard flow: type, Enter to check, Enter for the next verb. On a wrong
//! answer, ⌘Enter (or "I was right") counts it as correct and moves on.
//! ⌘E reveals the hint (the example sentence) before answering.

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, h_flex,
    input::{Input, InputEvent, InputState},
    tag::Tag,
    v_flex,
};
use gpui_kit::*;

use super::kit::{self, Outcome};
use super::{NewSession, RevealHint};
use crate::content::{self, PrefixVerb};
use crate::practice::Drill;
use crate::practice::check::{self, Verdict};
use crate::practice::session::Session;
use crate::practice::setup::{Catalog, CatalogItem, Facet, FacetOption, Setup};
use crate::store::{Attempt, Store};

const CONTEXT: &str = "PrefixVerbsDrill";

/// The drill's items for its setup: every verb, separable or not.
pub(super) fn catalog() -> Catalog {
    let separability = |separable| if separable { "separable" } else { "inseparable" };
    Catalog {
        items: content::get()
            .prefix_verbs
            .iter()
            .map(|verb| CatalogItem {
                key: verb.verb.clone(),
                level: verb.level,
                facets: vec![("separable", separability(verb.separable))],
            })
            .collect(),
        facets: vec![Facet {
            id: "separable",
            label: "Verbs",
            options: vec![
                FacetOption { id: "separable", label: "Separable" },
                FacetOption { id: "inseparable", label: "Inseparable" },
            ],
            multiple: false,
        }],
    }
}

fn find_verb(key: &str) -> Option<&'static PrefixVerb> {
    content::get().prefix_verb(key)
}

enum Phase {
    Answering { hint_shown: bool },
    Feedback { answer: String, outcome: Outcome, hinted: bool },
}

pub struct PrefixVerbsDrill {
    setup: Setup,
    input: Entity<InputState>,
    focus_handle: FocusHandle,
    session: Option<Session>,
    phase: Phase,
    error: Option<SharedString>,
    _input_subscription: Subscription,
}

impl PrefixVerbsDrill {
    /// A drill drawing its sessions from the items that match `setup`.
    pub fn new(setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type the English meaning…"));
        let input_subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { secondary, .. } = event {
                this.on_enter(*secondary, window, cx);
            }
        });

        let mut this = Self {
            setup,
            input,
            focus_handle: cx.focus_handle(),
            session: None,
            phase: Phase::Answering { hint_shown: false },
            error: None,
            _input_subscription: input_subscription,
        };
        this.start_session(window, cx);
        this
    }

    fn start_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys = self.setup.keys(&catalog());
        match Session::new(Drill::PrefixVerbs, keys, cx.global::<Store>(), self.setup.length) {
            Ok(mut session) => {
                if let Some(key) = super::take_pinned(Drill::PrefixVerbs, cx) {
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

    fn current_verb(&self) -> Option<&'static PrefixVerb> {
        self.session.as_ref()?.current().and_then(find_verb)
    }

    /// Clears the input for the current verb, or focuses the view once the session is over.
    fn show_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Answering { hint_shown: false };
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_readonly(false, cx);
        });
        if self.current_verb().is_some() {
            self.input.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    fn on_enter(&mut self, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        match &self.phase {
            Phase::Answering { .. } => self.submit(cx),
            Phase::Feedback { outcome, .. } => {
                let correct = outcome.is_correct() || secondary;
                self.advance(correct, window, cx)
            }
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let (Some(verb), &Phase::Answering { hint_shown }) = (self.current_verb(), &self.phase) else { return };
        let answer = self.input.read(cx).value().trim().to_string();
        if answer.is_empty() {
            return;
        }

        let outcome = match check::check_meaning(&answer, verb.meanings.iter().map(String::as_str)) {
            Verdict::Correct => Outcome::Correct,
            Verdict::Close { expected } => Outcome::Close { answer: answer.clone(), expected },
            Verdict::Wrong => Outcome::Wrong,
        };
        self.input.update(cx, |input, cx| input.set_readonly(true, cx));
        self.phase = Phase::Feedback { answer, outcome, hinted: hint_shown };
        cx.notify();
    }

    /// Records the shown verb with its final outcome and moves to the next one.
    fn advance(&mut self, correct: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Feedback { answer, hinted, .. } = &self.phase else { return };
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

    fn on_new_session(&mut self, _: &NewSession, window: &mut Window, cx: &mut Context<Self>) {
        if self.current_verb().is_none() {
            self.start_session(window, cx);
        }
    }

    fn render_item(&self, session: &Session, verb: &PrefixVerb, cx: &mut Context<Self>) -> Div {
        let hint = match &self.phase {
            Phase::Answering { hint_shown } => {
                let reveal = cx.listener(|this, _, window, cx| this.reveal_hint(&RevealHint, window, cx));
                Some(kit::hint(*hint_shown, verb.example_de.clone(), reveal, cx))
            }
            Phase::Feedback { .. } => None,
        };

        v_flex()
            .gap_6()
            .child(kit::header("prefix-verbs", session, cx))
            .child(kit::prompt(verb.verb.clone(), verb.level, div().children(hint)))
            .child(Input::new(&self.input).large())
            .children(match &self.phase {
                Phase::Feedback { outcome, .. } => Some(self.render_feedback(verb, outcome, cx)),
                Phase::Answering { .. } => None,
            })
    }

    fn render_feedback(&self, verb: &PrefixVerb, outcome: &Outcome, cx: &mut Context<Self>) -> Div {
        let separability =
            Tag::secondary().small().outline().child(if verb.separable { "trennbar" } else { "untrennbar" });
        let details = kit::details(cx)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(verb.verb.clone()))
                    .child(separability)
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{} + {}", verb.prefix, verb.base)),
                    ),
            )
            .child(kit::detail("Meanings", verb.meanings.join(", "), cx))
            .child(kit::detail(
                "Example",
                v_flex()
                    .child(div().italic().child(verb.example_de.clone()))
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(verb.example_en.clone())),
                cx,
            ));

        let correct = outcome.is_correct();
        let next = cx.listener(move |this, _, window, cx| this.advance(correct, window, cx));
        let override_ = (!correct).then(|| cx.listener(|this, _, window, cx| this.advance(true, window, cx)));
        v_flex().gap_4().child(kit::verdict(outcome, cx)).child(details).child(kit::actions(next, override_))
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let review = session
            .missed()
            .iter()
            .filter_map(|key| find_verb(key))
            .map(|verb| (verb.verb.clone(), verb.meanings.join(", ")))
            .collect();
        let new_session = cx.listener(|this, _, window, cx| this.start_session(window, cx));
        kit::summary(Drill::PrefixVerbs, session, review, new_session, cx)
    }
}

impl Render for PrefixVerbsDrill {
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
            .child(kit::frame("prefix-verbs", self.error.clone(), body))
    }
}
