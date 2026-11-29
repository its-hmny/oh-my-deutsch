//! Articles drill: show a noun, pick der / die / das, see why, move on.
//!
//! Keyboard: `1` / `2` / `3` answer, `E` reveals the English meaning before
//! answering, `Enter` / `Space` continue. Correct answers move on by themselves
//! after a short pause; wrong ones wait so the hint can be read.
//!
//! The drill's buttons are not Tab stops: each has its own shortcut, and a
//! focused button would also activate on `Enter` / `Space`, answering twice.

use std::sync::Once;
use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    group_box::GroupBox,
    h_flex,
    kbd::Kbd,
    progress::Progress,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::content::{self, Article, Noun};
use crate::practice::Drill;
use crate::practice::session::{DEFAULT_SIZE, Session};
use crate::store::Store;
use crate::ui::page;

actions!(articles_drill, [ChooseDer, ChooseDie, ChooseDas, ToggleEnglish, Continue]);

const CONTEXT: &str = "ArticlesDrill";

/// How long a correct answer stays on screen before the next noun.
const AUTO_ADVANCE: Duration = Duration::from_millis(1000);

const ARTICLES: [Article; 3] = [Article::Der, Article::Die, Article::Das];

fn bind_keys(cx: &mut App) {
    static BOUND: Once = Once::new();
    BOUND.call_once(|| {
        cx.bind_keys([
            KeyBinding::new("1", ChooseDer, Some(CONTEXT)),
            KeyBinding::new("2", ChooseDie, Some(CONTEXT)),
            KeyBinding::new("3", ChooseDas, Some(CONTEXT)),
            KeyBinding::new("e", ToggleEnglish, Some(CONTEXT)),
            // The binding listed last is the one shown in the key hints.
            KeyBinding::new("space", Continue, Some(CONTEXT)),
            KeyBinding::new("enter", Continue, Some(CONTEXT)),
        ]);
    });
}

fn choose_action(article: Article) -> Box<dyn Action> {
    match article {
        Article::Der => Box::new(ChooseDer),
        Article::Die => Box::new(ChooseDie),
        Article::Das => Box::new(ChooseDas),
    }
}

fn noun(word: &str) -> &'static Noun {
    content::get().nouns.iter().find(|noun| noun.word == word).expect("session keys come from the noun list")
}

enum Phase {
    /// Waiting for an answer; `show_english` is the learner's on-demand reveal.
    Answering { show_english: bool },
    /// The answer is in and its feedback is on screen.
    Feedback { chosen: Article },
    /// The queue is empty.
    Summary,
}

pub struct ArticlesDrill {
    focus_handle: FocusHandle,
    session: Option<Session>,
    phase: Phase,
    /// Words answered wrong at least once this session, in order.
    to_review: Vec<&'static str>,
    /// The pending auto-advance after a correct answer; dropping it cancels it.
    auto_advance: Option<Task<()>>,
    error: Option<SharedString>,
}

impl ArticlesDrill {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut this = Self {
            focus_handle,
            session: None,
            phase: Phase::Summary,
            to_review: Vec::new(),
            auto_advance: None,
            error: None,
        };
        this.start_session(cx);
        this
    }

    fn start_session(&mut self, cx: &mut Context<Self>) {
        let keys = content::get().nouns.iter().map(|noun| noun.word.clone());
        match Session::new(Drill::Articles, keys, cx.global::<Store>(), DEFAULT_SIZE) {
            Ok(session) => {
                self.phase =
                    if session.current().is_some() { Phase::Answering { show_english: false } } else { Phase::Summary };
                self.session = Some(session);
                self.error = None;
            }
            Err(err) => {
                self.session = None;
                self.phase = Phase::Summary;
                self.error = Some(format!("Couldn't start a session: {err}").into());
            }
        }
        self.to_review.clear();
        self.auto_advance = None;
        cx.notify();
    }

    fn current_noun(&self) -> Option<&'static Noun> {
        self.session.as_ref()?.current().map(noun)
    }

    fn choose(&mut self, chosen: Article, cx: &mut Context<Self>) {
        let Phase::Answering { .. } = self.phase else {
            return;
        };
        let Some(noun) = self.current_noun() else {
            return;
        };

        self.phase = Phase::Feedback { chosen };
        if chosen == noun.article {
            self.auto_advance = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(AUTO_ADVANCE).await;
                this.update(cx, |this, cx| this.advance(cx)).ok();
            }));
        } else if !self.to_review.contains(&noun.word.as_str()) {
            self.to_review.push(&noun.word);
        }
        cx.notify();
    }

    /// Records the answer on screen and shows the next noun, or the summary.
    fn advance(&mut self, cx: &mut Context<Self>) {
        let Phase::Feedback { chosen } = self.phase else {
            return;
        };
        let (Some(noun), Some(session)) = (self.current_noun(), self.session.as_mut()) else {
            return;
        };
        self.auto_advance = None;

        let correct = chosen == noun.article;
        if let Err(err) = session.finish_current(cx.global_mut::<Store>(), correct, chosen.as_str()) {
            self.error = Some(format!("Couldn't save this answer: {err}").into());
        }
        self.phase =
            if session.current().is_some() { Phase::Answering { show_english: false } } else { Phase::Summary };
        cx.notify();
    }

    fn on_continue(&mut self, _: &Continue, _: &mut Window, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Answering { .. } => {}
            Phase::Feedback { .. } => self.advance(cx),
            Phase::Summary => self.start_session(cx),
        }
    }

    fn on_toggle_english(&mut self, _: &ToggleEnglish, _: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Answering { show_english } = &mut self.phase {
            *show_english = !*show_english;
            cx.notify();
        }
    }

    fn render_progress(&self, session: &Session, cx: &App) -> impl IntoElement {
        let done = session.answered as usize;
        let total = done + session.remaining();
        h_flex()
            .gap_3()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .flex_1()
                    .child(Progress::new("articles-progress").value(100. * done as f32 / total.max(1) as f32)),
            )
            .child(format!("{} left · {} / {} correct", session.remaining(), session.correct, session.answered))
    }

    fn render_answer_buttons(&self, noun: &Noun, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = match self.phase {
            Phase::Feedback { chosen } => Some(chosen),
            _ => None,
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

    fn render_english(&self, noun: &Noun, show: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if show {
            return div().text_color(cx.theme().muted_foreground).child(noun.en.clone()).into_any_element();
        }
        Button::new("show-english")
            .tab_stop(false)
            .ghost()
            .small()
            .icon(IconName::Eye)
            .label("Show English")
            .children(Kbd::binding_for_action(&ToggleEnglish, Some(CONTEXT), window))
            .on_click(cx.listener(|this, _, window, cx| this.on_toggle_english(&ToggleEnglish, window, cx)))
            .into_any_element()
    }

    fn render_feedback(
        &self,
        noun: &Noun,
        chosen: Article,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let correct = chosen == noun.article;
        let theme = cx.theme();
        let (icon, color, verdict) = if correct {
            (IconName::CircleCheck, theme.success, "Correct".to_string())
        } else {
            (IconName::CircleX, theme.danger, format!("Not {} —", chosen.as_str()))
        };
        let plural = match &noun.plural {
            Some(plural) => format!("Plural: die {plural}"),
            None => "No plural in common use".to_string(),
        };

        v_flex()
            .items_center()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_lg()
                    .child(Icon::new(icon).text_color(color))
                    .child(div().text_color(color).font_weight(FontWeight::MEDIUM).child(verdict))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                        "{} {}",
                        noun.article.as_str(),
                        noun.word
                    ))),
            )
            .child(div().child(noun.en.clone()))
            .child(div().text_sm().text_color(theme.muted_foreground).child(plural))
            .children(noun.hint.as_ref().map(|hint| {
                h_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(Icon::new(IconName::Info).small())
                    .child(hint.clone())
            }))
            .when(!correct, |this| {
                this.child(
                    Button::new("continue")
                        .tab_stop(false)
                        .primary()
                        .mt_2()
                        .label("Next")
                        .children(Kbd::binding_for_action(&Continue, Some(CONTEXT), window))
                        .on_click(cx.listener(|this, _, _, cx| this.advance(cx))),
                )
            })
    }

    fn render_card(&self, session: &Session, noun: &Noun, window: &Window, cx: &mut Context<Self>) -> Div {
        let below = match self.phase {
            Phase::Answering { show_english } => self.render_english(noun, show_english, window, cx),
            Phase::Feedback { chosen } => self.render_feedback(noun, chosen, window, cx).into_any_element(),
            Phase::Summary => unreachable!("a card is only shown while a noun is current"),
        };

        v_flex().size_full().p_8().gap_6().child(self.render_progress(session, cx)).child(
            // Anchored to the top, so the noun and buttons stay put when feedback appears.
            v_flex()
                .flex_1()
                .items_center()
                .pt_24()
                .gap_6()
                .child(div().text_3xl().font_weight(FontWeight::SEMIBOLD).child(noun.word.clone()))
                .child(self.render_answer_buttons(noun, window, cx))
                .child(v_flex().items_center().min_h_32().child(below)),
        )
    }

    fn render_summary(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let (answered, correct) = self.session.as_ref().map_or((0, 0), |s| (s.answered, s.correct));
        let description = match (100 * correct).checked_div(answered) {
            Some(percent) => format!("{correct} of {answered} answers correct ({percent}%)."),
            None => "Nothing to practice right now.".to_string(),
        };
        let stats = cx.global::<Store>().stats(Drill::Articles).unwrap_or_default();
        let overall = format!("Overall: {} seen · {} mastered · {} due", stats.seen, stats.mastered, stats.due);

        let review = if self.to_review.is_empty() {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("No mistakes this session.")
                .into_any_element()
        } else {
            v_flex()
                .id("articles-review")
                .overflow_y_scroll()
                .gap_1()
                .children(self.to_review.iter().map(|&word| {
                    let noun = noun(word);
                    h_flex()
                        .gap_3()
                        .child(div().w_48().font_weight(FontWeight::MEDIUM).child(format!(
                            "{} {}",
                            noun.article.as_str(),
                            noun.word
                        )))
                        .child(div().text_color(cx.theme().muted_foreground).child(noun.en.clone()))
                }))
                .into_any_element()
        };

        page("Session complete", description, cx)
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        Button::new("new-session")
                            .tab_stop(false)
                            .primary()
                            .icon(IconName::RotateCw)
                            .label("New session")
                            .children(Kbd::binding_for_action(&Continue, Some(CONTEXT), window))
                            .on_click(cx.listener(|this, _, _, cx| this.start_session(cx))),
                    )
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(overall)),
            )
            .child(GroupBox::new().title("To review").flex_1().min_h_0().child(review))
    }
}

impl Render for ArticlesDrill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (self.session.as_ref(), self.current_noun()) {
            (Some(session), Some(noun)) if !matches!(self.phase, Phase::Summary) => {
                self.render_card(session, noun, window, cx)
            }
            _ => self.render_summary(window, cx),
        };

        v_flex()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &ChooseDer, _, cx| this.choose(Article::Der, cx)))
            .on_action(cx.listener(|this, _: &ChooseDie, _, cx| this.choose(Article::Die, cx)))
            .on_action(cx.listener(|this, _: &ChooseDas, _, cx| this.choose(Article::Das, cx)))
            .on_action(cx.listener(Self::on_toggle_english))
            .on_action(cx.listener(Self::on_continue))
            // Clicking empty space would otherwise drop focus and with it the shortcuts.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_handle.focus(window, cx)))
            .children(self.error.clone().map(|err| div().px_8().pt_4().child(Alert::error("articles-error", err))))
            .child(body)
    }
}
