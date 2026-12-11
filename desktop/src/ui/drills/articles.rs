//! Articles drill: show a noun, pick der / die / das, see why, move on.
//!
//! Keyboard: `1` / `2` / `3` answer, ⌘E reveals the hint (the English meaning)
//! before answering, `Enter` / `Space` continue once the details have been read.
//!
//! The drill's buttons are not Tab stops: each has its own shortcut, and a
//! focused button would also activate on `Enter` / `Space`, answering twice.

use gpui_kit::component::{
    Disableable as _, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    kbd::Kbd,
    v_flex,
};
use gpui_kit::*;

use super::kit::{self, Outcome};
use super::{NewSession, RevealHint};
use crate::content::{self, Article, Noun};
use crate::practice::Drill;
use crate::practice::session::Session;
use crate::practice::setup::{Catalog, CatalogItem, Facet, FacetOption, Setup};
use crate::store::{Attempt, Store};

actions!(articles_drill, [ChooseDer, ChooseDie, ChooseDas, Continue]);

const CONTEXT: &str = "ArticlesDrill";

const ARTICLES: [Article; 3] = [Article::Der, Article::Die, Article::Das];

/// Registers the drill's key bindings; called once at startup via [`super::init`].
pub(super) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("1", ChooseDer, Some(CONTEXT)),
        KeyBinding::new("2", ChooseDie, Some(CONTEXT)),
        KeyBinding::new("3", ChooseDas, Some(CONTEXT)),
        KeyBinding::new("space", Continue, Some(CONTEXT)),
        KeyBinding::new("enter", Continue, Some(CONTEXT)),
    ]);
}

fn choose_action(article: Article) -> Box<dyn Action> {
    match article {
        Article::Der => Box::new(ChooseDer),
        Article::Die => Box::new(ChooseDie),
        Article::Das => Box::new(ChooseDas),
    }
}

/// The drill's items for its setup: every noun, with its topic.
pub(super) fn catalog() -> Catalog {
    let content = content::get();
    let topics = content::TOPICS.iter().map(|&(id, label, _)| FacetOption { id, label }).collect();
    Catalog {
        items: content
            .nouns
            .iter()
            .map(|noun| CatalogItem {
                key: noun.word.clone(),
                level: noun.level,
                facets: vec![("topic", noun.topic.as_str())],
            })
            .collect(),
        facets: vec![Facet { id: "topic", label: "Topics", options: topics, multiple: true }],
    }
}

fn noun(word: &str) -> &'static Noun {
    content::get().noun(word).expect("session keys come from the noun list")
}

enum Phase {
    Answering {
        hint_shown: bool,
    },
    /// The answer is in and its feedback is on screen.
    Feedback {
        chosen: Article,
        hinted: bool,
    },
}

pub struct ArticlesDrill {
    setup: Setup,
    focus_handle: FocusHandle,
    session: Option<Session>,
    phase: Phase,
    error: Option<SharedString>,
}

impl ArticlesDrill {
    /// A drill drawing its sessions from the items that match `setup`.
    pub fn new(setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut this =
            Self { setup, focus_handle, session: None, phase: Phase::Answering { hint_shown: false }, error: None };
        this.start_session(cx);
        this
    }

    fn start_session(&mut self, cx: &mut Context<Self>) {
        let keys = self.setup.keys(&catalog());
        match Session::new(Drill::Articles, keys, cx.global::<Store>(), self.setup.length) {
            Ok(mut session) => {
                if let Some(key) = super::take_pinned(Drill::Articles, cx) {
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
        self.phase = Phase::Answering { hint_shown: false };
        cx.notify();
    }

    fn current_noun(&self) -> Option<&'static Noun> {
        self.session.as_ref()?.current().map(noun)
    }

    fn choose(&mut self, chosen: Article, cx: &mut Context<Self>) {
        let (&Phase::Answering { hint_shown }, Some(_)) = (&self.phase, self.current_noun()) else { return };
        self.phase = Phase::Feedback { chosen, hinted: hint_shown };
        cx.notify();
    }

    /// Records the answer on screen and shows the next noun, or the summary.
    fn advance(&mut self, cx: &mut Context<Self>) {
        let Phase::Feedback { chosen, hinted } = self.phase else { return };
        let (Some(noun), Some(session)) = (self.current_noun(), self.session.as_mut()) else { return };

        let attempt =
            Attempt { correct: chosen == noun.article, answer: chosen.as_str(), hinted, ..Default::default() };
        if let Err(err) = session.finish_current(cx.global_mut::<Store>(), attempt) {
            self.error = Some(format!("Couldn't save your answer: {err}").into());
        }
        self.phase = Phase::Answering { hint_shown: false };
        cx.notify();
    }

    fn on_continue(&mut self, _: &Continue, _: &mut Window, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Feedback { .. } => self.advance(cx),
            Phase::Answering { .. } if self.current_noun().is_none() => self.start_session(cx),
            Phase::Answering { .. } => {}
        }
    }

    fn on_new_session(&mut self, _: &NewSession, _: &mut Window, cx: &mut Context<Self>) {
        if self.current_noun().is_none() {
            self.start_session(cx);
        }
    }

    fn reveal_hint(&mut self, _: &RevealHint, _: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Answering { hint_shown } = &mut self.phase {
            *hint_shown = true;
            cx.notify();
        }
    }

    fn render_answer_buttons(&self, noun: &Noun, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = match self.phase {
            Phase::Feedback { chosen, .. } => Some(chosen),
            Phase::Answering { .. } => None,
        };
        h_flex().gap_3().children(ARTICLES.map(|article| {
            let action = choose_action(article);
            let kbd = Kbd::binding_for_action(action.as_ref(), Some(CONTEXT), window);
            let button = Button::new(article.as_str())
                .tab_stop(false)
                .large()
                .w_32()
                .label(article.as_str())
                .children(kbd)
                .on_click(cx.listener(move |this, _, _, cx| this.choose(article, cx)));
            match chosen {
                None => button.outline(),
                Some(_) if article == noun.article => button.success().selected(true),
                Some(chosen) if article == chosen => button.danger().selected(true),
                Some(_) => button.outline().disabled(true),
            }
        }))
    }

    fn render_feedback(&self, noun: &Noun, chosen: Article, cx: &mut Context<Self>) -> Div {
        let correct = chosen == noun.article;
        let outcome = if correct { Outcome::Correct } else { Outcome::Wrong };
        let plural = match &noun.plural {
            Some(plural) => format!("die {plural}"),
            None => "no plural in common use".to_string(),
        };

        let details = kit::details(cx)
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{} {}",
                noun.article.as_str(),
                noun.word
            )))
            .child(kit::detail("English", noun.en.clone(), cx))
            .child(kit::detail("Plural", plural, cx))
            .children(noun.hint.clone().map(|hint| kit::detail("Rule", hint, cx)));

        let next = cx.listener(|this, _, _, cx| this.advance(cx));
        v_flex()
            .gap_4()
            .child(kit::verdict(&outcome, cx))
            .child(details)
            .child(kit::actions(next, None::<fn(&ClickEvent, &mut Window, &mut App)>))
    }

    fn render_item(&self, session: &Session, noun: &Noun, window: &Window, cx: &mut Context<Self>) -> Div {
        let hint = match self.phase {
            Phase::Answering { hint_shown } => {
                let reveal = cx.listener(|this, _, window, cx| this.reveal_hint(&RevealHint, window, cx));
                Some(kit::hint(hint_shown, noun.en.clone(), reveal, cx))
            }
            Phase::Feedback { .. } => None,
        };

        v_flex()
            .gap_6()
            .child(kit::header("articles", session, cx))
            .child(kit::prompt(noun.word.clone(), noun.level, div().children(hint)))
            .child(self.render_answer_buttons(noun, window, cx))
            .children(match self.phase {
                Phase::Feedback { chosen, .. } => Some(self.render_feedback(noun, chosen, cx)),
                Phase::Answering { .. } => None,
            })
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let review = session
            .missed()
            .iter()
            .map(|word| {
                let noun = noun(word);
                (format!("{} {}", noun.article.as_str(), noun.word), noun.en.clone())
            })
            .collect();
        let new_session = cx.listener(|this, _, _, cx| this.start_session(cx));
        kit::summary(Drill::Articles, session, review, new_session, cx)
    }
}

impl Render for ArticlesDrill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (self.session.as_ref(), self.current_noun()) {
            (Some(session), Some(noun)) => self.render_item(session, noun, window, cx),
            (Some(session), None) => self.render_summary(session, cx),
            (None, _) => div(),
        };

        div()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &ChooseDer, _, cx| this.choose(Article::Der, cx)))
            .on_action(cx.listener(|this, _: &ChooseDie, _, cx| this.choose(Article::Die, cx)))
            .on_action(cx.listener(|this, _: &ChooseDas, _, cx| this.choose(Article::Das, cx)))
            .on_action(cx.listener(Self::reveal_hint))
            .on_action(cx.listener(Self::on_continue))
            .on_action(cx.listener(Self::on_new_session))
            // Clicking empty space would otherwise drop focus and with it the shortcuts.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_handle.focus(window, cx)))
            .child(kit::frame("articles", self.error.clone(), body))
    }
}
