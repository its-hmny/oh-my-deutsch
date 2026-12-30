//! Drills section: a list of drills with progress, each drill's setup screen,
//! and the open drill's view.
//!
//! Each drill lives in its own submodule and exposes a `catalog()` (its items
//! and filters, for [`setup`]) and a view entity with `new(setup, window, cx)`.
//! Drills read content via `crate::content::get()` and progress via the `Store`
//! global, and build their screens from [`kit`] so they all share one layout
//! and key map.

mod articles;
mod cases;
mod irregular_verbs;
mod kit;
mod lesson_review;
mod prefix_verbs;
mod setup;
mod vocabulary;

use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    group_box::GroupBox,
    h_flex, v_flex,
};
use gpui_kit::*;

use super::page;
use crate::practice::Drill;
use crate::practice::setup::{self as drill_setup, Catalog, Setup};
use crate::store::Store;
use crate::ui::kit::secondary;

// Shared by every drill; each handles them on its root element. Bindings in a
// drill's own context, or a focused input's Enter, take precedence.
actions!(drills, [RevealHint, NewSession, ChangeSetup]);

/// Key context wrapping the open drill, and the warm-up review in a lesson.
pub const CONTEXT: &str = "Drill";

/// `drill`'s items and filters, for `helpers/screenshots`.
#[cfg(feature = "screenshots")]
pub fn catalog(drill: Drill, store: &Store) -> Catalog {
    drill.catalog(store)
}

pub use lesson_review::{ContinueToLesson, LessonReviewDrill};

impl Drill {
    pub fn title(self) -> &'static str {
        match self {
            Drill::Articles => "Articles (der/die/das)",
            Drill::PrefixVerbs => "Prefix verbs → meaning",
            Drill::IrregularVerbs => "Irregular verbs (Präteritum / Partizip II)",
            Drill::VocabularyEnDe => "Vocabulary: English → German",
            Drill::VocabularyDeEn => "Vocabulary: German → English",
            Drill::LessonReview => "Lesson review (Wiederholung)",
            Drill::Cases => "Cases (Kasus)",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Drill::Articles => IconName::CaseSensitive,
            Drill::PrefixVerbs => IconName::Replace,
            Drill::IrregularVerbs => IconName::RefreshCw,
            Drill::VocabularyEnDe | Drill::VocabularyDeEn => IconName::Globe,
            Drill::LessonReview => IconName::BookOpen,
            Drill::Cases => IconName::Frame,
        }
    }

    /// The drill's items and filters, for its setup. The lesson review's depend on the lessons done.
    fn catalog(self, store: &Store) -> Catalog {
        match self {
            Drill::Articles => articles::catalog(),
            Drill::PrefixVerbs => prefix_verbs::catalog(),
            Drill::IrregularVerbs => irregular_verbs::catalog(),
            Drill::VocabularyEnDe | Drill::VocabularyDeEn => vocabulary::catalog(),
            Drill::LessonReview => lesson_review::catalog(store),
            Drill::Cases => cases::catalog(),
        }
    }
}

/// The drill currently open in the pane.
enum OpenDrill {
    Articles(Entity<articles::ArticlesDrill>),
    PrefixVerbs(Entity<prefix_verbs::PrefixVerbsDrill>),
    IrregularVerbs(Entity<irregular_verbs::IrregularVerbsDrill>),
    Vocabulary(Entity<vocabulary::VocabularyDrill>),
    LessonReview(Entity<lesson_review::LessonReviewDrill>),
    Cases(Entity<cases::CasesDrill>),
}

impl OpenDrill {
    fn new(drill: Drill, setup: Setup, window: &mut Window, cx: &mut App) -> Self {
        match drill {
            Drill::Articles => Self::Articles(cx.new(|cx| articles::ArticlesDrill::new(setup, window, cx))),
            Drill::PrefixVerbs => {
                Self::PrefixVerbs(cx.new(|cx| prefix_verbs::PrefixVerbsDrill::new(setup, window, cx)))
            }
            Drill::IrregularVerbs => {
                Self::IrregularVerbs(cx.new(|cx| irregular_verbs::IrregularVerbsDrill::new(setup, window, cx)))
            }
            Drill::VocabularyEnDe | Drill::VocabularyDeEn => {
                Self::Vocabulary(cx.new(|cx| vocabulary::VocabularyDrill::new(drill, setup, window, cx)))
            }
            Drill::LessonReview => {
                Self::LessonReview(cx.new(|cx| lesson_review::LessonReviewDrill::new(setup, window, cx)))
            }
            Drill::Cases => Self::Cases(cx.new(|cx| cases::CasesDrill::new(setup, window, cx))),
        }
    }

    fn view(&self) -> AnyView {
        match self {
            Self::Articles(view) => view.clone().into(),
            Self::PrefixVerbs(view) => view.clone().into(),
            Self::IrregularVerbs(view) => view.clone().into(),
            Self::Vocabulary(view) => view.clone().into(),
            Self::LessonReview(view) => view.clone().into(),
            Self::Cases(view) => view.clone().into(),
        }
    }
}

/// An item to show first in the next session of its drill, e.g. from a chat correction.
#[derive(Default)]
struct PinnedItem(Option<(Drill, String)>);

impl Global for PinnedItem {}

/// Takes the item pinned for `drill`, if any. A drill calls this when it builds a session.
pub(super) fn take_pinned(drill: Drill, cx: &mut App) -> Option<String> {
    let pinned = &mut cx.default_global::<PinnedItem>().0;
    if pinned.as_ref().is_some_and(|(pinned_drill, _)| *pinned_drill == drill) {
        pinned.take().map(|(_, key)| key)
    } else {
        None
    }
}

/// Registers the drills' key bindings. Call once at startup.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(secondary!("e"), RevealHint, Some(CONTEXT)),
        KeyBinding::new("enter", NewSession, Some(CONTEXT)),
    ]);
    articles::init(cx);
    lesson_review::init(cx);
    cases::init(cx);
}

/// What the pane shows for the selected drill.
enum Screen {
    Setup { view: Entity<setup::SetupView>, _subscription: Subscription },
    Drill(OpenDrill),
}

pub struct DrillsPane {
    open: Option<(Drill, Screen)>,
}

impl DrillsPane {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { open: None }
    }

    /// Shows `drill`'s setup screen, from which the learner starts a session.
    pub fn open(&mut self, drill: Drill, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| setup::SetupView::new(drill, drill.catalog(cx.global::<Store>()), window, cx));
        let subscription = cx.subscribe_in(&view, window, move |this, _, setup::StartDrill(setup), window, cx| {
            this.start(drill, setup.clone(), window, cx);
        });
        self.open = Some((drill, Screen::Setup { view, _subscription: subscription }));
        cx.notify();
    }

    /// Opens `drill` with its saved setup, skipping the setup screen, and the item `key` first in its session.
    pub fn open_with_item(&mut self, drill: Drill, key: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.set_global(PinnedItem(Some((drill, key))));
        let store = cx.global::<Store>();
        let setup = drill_setup::load(store, drill, &drill.catalog(store));
        self.open = Some((drill, Screen::Drill(OpenDrill::new(drill, setup, window, cx))));
        cx.notify();
    }

    /// Remembers `setup` for `drill` and starts a session with it.
    fn start(&mut self, drill: Drill, setup: Setup, window: &mut Window, cx: &mut Context<Self>) {
        // A failed save only loses the remembered choice; the session still starts.
        let _ = drill_setup::save(cx.global_mut::<Store>(), drill, &setup);
        self.open = Some((drill, Screen::Drill(OpenDrill::new(drill, setup, window, cx))));
        cx.notify();
    }

    fn change_setup(&mut self, _: &ChangeSetup, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((drill, Screen::Drill(_))) = self.open {
            self.open(drill, window, cx);
        }
    }

    fn render_list(&self, cx: &mut Context<Self>) -> Div {
        let store = cx.global::<Store>();
        let entries: Vec<_> = Drill::ALL
            .into_iter()
            .map(|drill| {
                let catalog = drill.catalog(store);
                let setup = drill_setup::load(store, drill, &catalog);
                let counts = drill_setup::counts(store, drill, &setup.keys(&catalog)).unwrap_or_default();
                let summary = format!(
                    "{} of {} items · {} seen · {} mastered · {} due",
                    counts.items,
                    catalog.items.len(),
                    counts.seen,
                    counts.mastered,
                    counts.due
                );
                let muted = cx.theme().muted_foreground;
                h_flex()
                    .gap_3()
                    .child(drill.icon())
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(drill.title()))
                            .child(div().text_sm().text_color(muted).child(setup.describe(&catalog)))
                            .child(div().text_sm().text_color(muted).child(summary)),
                    )
                    .child(
                        Button::new(drill.as_str())
                            .primary()
                            .small()
                            .label("Start")
                            .on_click(cx.listener(move |this, _, window, cx| this.open(drill, window, cx))),
                    )
            })
            .collect();

        page("Drills", "Quick, focused practice on tricky vocabulary.", cx)
            .child(GroupBox::new().title("Available drills").children(entries))
    }
}

impl Render for DrillsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((drill, screen)) = &self.open else {
            return self.render_list(cx);
        };
        let view: AnyView = match screen {
            Screen::Setup { view, .. } => view.clone().into(),
            Screen::Drill(open) => open.view(),
        };

        v_flex()
            .size_full()
            .on_action(cx.listener(Self::change_setup))
            .child(
                h_flex()
                    .px_4()
                    .py_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Button::new("back-to-drills")
                            .ghost()
                            .small()
                            .icon(IconName::ChevronLeft)
                            .label("All drills")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open = None;
                                cx.notify();
                            })),
                    )
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(drill.title())),
            )
            .child(div().flex_1().min_h_0().overflow_hidden().key_context(CONTEXT).child(view))
    }
}
