//! Vocabulary: the learner sees a word from the lessons and types its translation.
//!
//! One view serves both drills: English → German ([`Drill::VocabularyEnDe`]),
//! where a noun's article is optional but checked when typed, and German →
//! English ([`Drill::VocabularyDeEn`]), where the meaning is fuzzy-matched.
//!
//! Keyboard flow: type, Enter to check, Enter for the next word. On a wrong
//! answer, ⌘Enter (or "I was right") counts it as correct and moves on.
//! ⌘E reveals the hint (the answer's first letter) before answering.

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, h_flex,
    input::{Input, InputEvent, InputState},
    tag::Tag,
    v_flex,
};
use gpui_kit::*;

use super::kit::{self, Outcome};
use super::{NewSession, RevealHint};
use crate::content::vocabulary::{PartOfSpeech, Word};
use crate::content::{self, Article};
use crate::practice::Drill;
use crate::practice::check::{self, Verdict};
use crate::practice::session::Session;
use crate::practice::setup::{Catalog, CatalogItem, Facet, FacetOption, Setup};
use crate::store::{Attempt, Store};

const CONTEXT: &str = "VocabularyDrill";

/// The drills' items for their setup: every word, with its topics and part of speech.
pub(super) fn catalog() -> Catalog {
    let content = content::get();
    let topics = content::TOPICS.iter().map(|&(id, label, _)| FacetOption { id, label }).collect();
    let parts = PartOfSpeech::ALL.iter().map(|part| FacetOption { id: part.id(), label: part.label() }).collect();
    Catalog {
        items: content
            .vocabulary
            .iter()
            .map(|word| CatalogItem {
                key: word.key.clone(),
                level: word.level,
                facets: word.topics.iter().map(|topic| ("topic", *topic)).chain([("part", word.part.id())]).collect(),
            })
            .collect(),
        facets: vec![
            Facet { id: "topic", label: "Topics", options: topics, multiple: true },
            Facet { id: "part", label: "Words", options: parts, multiple: false },
        ],
    }
}

fn find_word(key: &str) -> Option<&'static Word> {
    content::get().word(key)
}

/// English → German, or German → English.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    ToGerman,
    ToEnglish,
}

impl Direction {
    fn prompt(self, word: &Word) -> String {
        match self {
            Direction::ToGerman => word.glosses[0].clone(),
            Direction::ToEnglish => word.german(),
        }
    }

    /// The answer's first letter, with the article for a German noun: `der H…`, `to d…`.
    fn hint(self, word: &Word) -> String {
        let initial = |text: &str| text.chars().next().map(String::from).unwrap_or_default();
        match self {
            Direction::ToGerman => {
                let articles: Vec<&str> = word.articles.iter().map(|article| article.as_str()).collect();
                let plural = if word.plural_only { " (plural)" } else { "" };
                match articles.is_empty() {
                    true => format!("{}…", initial(&word.key)),
                    false => format!("{} {}…{plural}", articles.join("/"), initial(&word.key)),
                }
            }
            Direction::ToEnglish => {
                let meaning = &word.meanings[0];
                match meaning.strip_prefix("to ") {
                    Some(verb) => format!("to {}…", initial(verb)),
                    None => format!("{}…", initial(meaning)),
                }
            }
        }
    }

    /// The line the summary shows for a missed word: what was asked, and its answer.
    fn review(self, word: &Word) -> (String, String) {
        match self {
            Direction::ToGerman => (word.glosses[0].clone(), word.german()),
            Direction::ToEnglish => (word.german(), word.meanings.join(", ")),
        }
    }
}

enum Phase {
    Answering { hint_shown: bool },
    Feedback { answer: String, outcome: Outcome, hinted: bool, wrong_article: bool },
}

pub struct VocabularyDrill {
    drill: Drill,
    direction: Direction,
    setup: Setup,
    input: Entity<InputState>,
    focus_handle: FocusHandle,
    session: Option<Session>,
    phase: Phase,
    error: Option<SharedString>,
    _input_subscription: Subscription,
}

impl VocabularyDrill {
    /// `drill` is [`Drill::VocabularyEnDe`] or [`Drill::VocabularyDeEn`]; sessions draw from the
    /// words that match `setup`.
    pub fn new(drill: Drill, setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let direction = match drill {
            Drill::VocabularyDeEn => Direction::ToEnglish,
            _ => Direction::ToGerman,
        };
        let placeholder = match direction {
            Direction::ToGerman => "Type the German word…",
            Direction::ToEnglish => "Type the English meaning…",
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let input_subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { secondary, .. } = event {
                this.on_enter(*secondary, window, cx);
            }
        });

        let mut this = Self {
            drill,
            direction,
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
        match Session::new(self.drill, keys, cx.global::<Store>(), self.setup.length) {
            Ok(mut session) => {
                if let Some(key) = super::take_pinned(self.drill, cx) {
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

    fn current_word(&self) -> Option<&'static Word> {
        self.session.as_ref()?.current().and_then(find_word)
    }

    /// Clears the input for the current word, or focuses the view once the session is over.
    fn show_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Answering { hint_shown: false };
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_readonly(false, cx);
        });
        if self.current_word().is_some() {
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
        let (Some(word), &Phase::Answering { hint_shown }) = (self.current_word(), &self.phase) else { return };
        let answer = self.input.read(cx).value().trim().to_string();
        if answer.is_empty() {
            return;
        }

        let (verdict, wrong_article) = match self.direction {
            Direction::ToGerman => {
                let articles: Vec<&str> = word.articles.iter().map(|article| article.as_str()).collect();
                let result = check::check_word(&answer, &articles, word.forms());
                (result.verdict, result.wrong_article)
            }
            Direction::ToEnglish => (check::check_meaning(&answer, word.meanings.iter().map(String::as_str)), false),
        };
        let outcome = match verdict {
            Verdict::Correct => Outcome::Correct,
            Verdict::Close { expected } => Outcome::Close { answer: answer.clone(), expected },
            Verdict::Wrong => Outcome::Wrong,
        };
        self.input.update(cx, |input, cx| input.set_readonly(true, cx));
        self.phase = Phase::Feedback { answer, outcome, hinted: hint_shown, wrong_article };
        cx.notify();
    }

    /// Records the shown word with its final outcome and moves to the next one.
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
        if self.current_word().is_none() {
            self.start_session(window, cx);
        }
    }

    fn id(&self) -> &'static str {
        match self.direction {
            Direction::ToGerman => "vocabulary-en-de",
            Direction::ToEnglish => "vocabulary-de-en",
        }
    }

    fn render_item(&self, session: &Session, word: &Word, cx: &mut Context<Self>) -> Div {
        let hint = match &self.phase {
            Phase::Answering { hint_shown } => {
                let reveal = cx.listener(|this, _, window, cx| this.reveal_hint(&RevealHint, window, cx));
                Some(kit::hint(*hint_shown, self.direction.hint(word), reveal, cx))
            }
            Phase::Feedback { .. } => None,
        };

        v_flex()
            .gap_6()
            .child(kit::header(self.id(), session, cx))
            .child(kit::prompt(self.direction.prompt(word), word.level, div().children(hint)))
            .child(Input::new(&self.input).large())
            .children(match &self.phase {
                Phase::Feedback { outcome, wrong_article, .. } => {
                    Some(self.render_feedback(word, outcome, *wrong_article, cx))
                }
                Phase::Answering { .. } => None,
            })
    }

    fn render_feedback(&self, word: &Word, outcome: &Outcome, wrong_article: bool, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let part = match word.part {
            PartOfSpeech::Noun => "noun",
            PartOfSpeech::Verb => "verb",
            PartOfSpeech::Other => "word",
        };
        let plural = (word.part == PartOfSpeech::Noun).then(|| {
            let plural = match (&word.plural, word.plural_only) {
                (_, true) => "plural only".to_string(),
                (Some(plural), _) => format!("die {plural}"),
                (None, _) => "no plural".to_string(),
            };
            kit::detail("Plural", plural, cx)
        });
        let lessons: Vec<String> =
            word.lessons.iter().filter_map(|id| content::get().lesson(id)).map(|lesson| lesson.title.clone()).collect();

        let details = kit::details(cx)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(word.german()))
                    .child(Tag::secondary().small().outline().child(part)),
            )
            .children(plural)
            .children(
                (!word.alternatives.is_empty()).then(|| kit::detail("Also accepted", word.alternatives.join(", "), cx)),
            )
            .child(kit::detail("English", word.glosses.join("; "), cx))
            .children(word.note.clone().map(|note| kit::detail("Note", note, cx)))
            .children(word.extra.iter().map(|(label, value)| kit::detail(label.clone(), value.clone(), cx)))
            .children((!lessons.is_empty()).then(|| {
                kit::detail(
                    if lessons.len() == 1 { "Lesson" } else { "Lessons" },
                    div().text_sm().text_color(muted).child(lessons.join(" · ")),
                    cx,
                )
            }));

        let article_line = wrong_article.then(|| {
            let article = word.articles.first().copied().unwrap_or(Article::Die);
            div().text_sm().child(format!("Wrong article: it's {} {}.", article.as_str(), word.key))
        });

        let correct = outcome.is_correct();
        let next = cx.listener(move |this, _, window, cx| this.advance(correct, window, cx));
        let override_ = (!correct).then(|| cx.listener(|this, _, window, cx| this.advance(true, window, cx)));
        v_flex()
            .gap_4()
            .child(kit::verdict(outcome, cx).children(article_line))
            .child(details)
            .child(kit::actions(next, override_))
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let review =
            session.missed().iter().filter_map(|key| find_word(key)).map(|w| self.direction.review(w)).collect();
        let new_session = cx.listener(|this, _, window, cx| this.start_session(window, cx));
        kit::summary(self.drill, session, review, new_session, cx)
    }
}

impl Render for VocabularyDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (self.session.as_ref(), self.current_word()) {
            (Some(session), Some(word)) => self.render_item(session, word, cx),
            (Some(session), None) => self.render_summary(session, cx),
            (None, _) => div(),
        };

        div()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::reveal_hint))
            .on_action(cx.listener(Self::on_new_session))
            .child(kit::frame(self.id(), self.error.clone(), body))
    }
}
