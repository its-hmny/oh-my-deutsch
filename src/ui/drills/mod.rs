//! Drills section: a list of drills with progress, and the open drill's view.
//!
//! Each drill lives in its own submodule and exposes a view entity with
//! `new(window, cx)`. Drills read content via `crate::content::get()` and
//! progress via the `Store` global, and build their screens from [`kit`] so
//! they all share one layout and key map.

mod articles;
mod irregular_verbs;
mod kit;
mod prefix_verbs;

use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    group_box::GroupBox,
    h_flex, v_flex,
};
use gpui_kit::*;

use super::page;
use crate::practice::Drill;
use crate::store::Store;

// Shared by every drill; each handles them on its root element. Bindings in a
// drill's own context, or a focused input's Enter, take precedence.
actions!(drills, [RevealHint, NewSession]);

/// Key context wrapping the open drill.
const CONTEXT: &str = "Drill";

impl Drill {
    pub fn title(self) -> &'static str {
        match self {
            Drill::Articles => "Articles (der/die/das)",
            Drill::PrefixVerbs => "Prefix verbs → meaning",
            Drill::IrregularVerbs => "Irregular verbs (Präteritum / Partizip II)",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Drill::Articles => IconName::CaseSensitive,
            Drill::PrefixVerbs => IconName::Replace,
            Drill::IrregularVerbs => IconName::RefreshCw,
        }
    }

    fn item_count(self) -> usize {
        let content = crate::content::get();
        match self {
            Drill::Articles => content.nouns.len(),
            Drill::PrefixVerbs => content.prefix_verbs.len(),
            Drill::IrregularVerbs => content.irregular_verbs.len(),
        }
    }
}

/// The drill currently open in the pane.
enum OpenDrill {
    Articles(Entity<articles::ArticlesDrill>),
    PrefixVerbs(Entity<prefix_verbs::PrefixVerbsDrill>),
    IrregularVerbs(Entity<irregular_verbs::IrregularVerbsDrill>),
}

impl OpenDrill {
    fn new(drill: Drill, window: &mut Window, cx: &mut App) -> Self {
        match drill {
            Drill::Articles => Self::Articles(cx.new(|cx| articles::ArticlesDrill::new(window, cx))),
            Drill::PrefixVerbs => Self::PrefixVerbs(cx.new(|cx| prefix_verbs::PrefixVerbsDrill::new(window, cx))),
            Drill::IrregularVerbs => {
                Self::IrregularVerbs(cx.new(|cx| irregular_verbs::IrregularVerbsDrill::new(window, cx)))
            }
        }
    }

    fn drill(&self) -> Drill {
        match self {
            Self::Articles(_) => Drill::Articles,
            Self::PrefixVerbs(_) => Drill::PrefixVerbs,
            Self::IrregularVerbs(_) => Drill::IrregularVerbs,
        }
    }

    fn view(&self) -> AnyView {
        match self {
            Self::Articles(view) => view.clone().into(),
            Self::PrefixVerbs(view) => view.clone().into(),
            Self::IrregularVerbs(view) => view.clone().into(),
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
        KeyBinding::new("cmd-e", RevealHint, Some(CONTEXT)),
        KeyBinding::new("enter", NewSession, Some(CONTEXT)),
    ]);
    articles::init(cx);
}

pub struct DrillsPane {
    open: Option<OpenDrill>,
}

impl DrillsPane {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { open: None }
    }

    /// Opens a drill, for `examples/screenshots.rs`.
    #[cfg(feature = "screenshots")]
    pub fn open(&mut self, drill: Drill, window: &mut Window, cx: &mut Context<Self>) {
        self.open = Some(OpenDrill::new(drill, window, cx));
        cx.notify();
    }

    /// Opens `drill` with the item `key` first in its session.
    pub fn open_with_item(&mut self, drill: Drill, key: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.set_global(PinnedItem(Some((drill, key))));
        self.open = Some(OpenDrill::new(drill, window, cx));
        cx.notify();
    }

    fn render_list(&self, cx: &mut Context<Self>) -> Div {
        let store = cx.global::<Store>();
        let entries: Vec<_> = Drill::ALL
            .into_iter()
            .map(|drill| {
                let stats = store.stats(drill).unwrap_or_default();
                let summary = format!(
                    "{} items · {} seen · {} mastered · {} due",
                    drill.item_count(),
                    stats.seen,
                    stats.mastered,
                    stats.due
                );
                h_flex()
                    .gap_3()
                    .child(drill.icon())
                    .child(
                        v_flex()
                            .flex_1()
                            .child(div().font_weight(FontWeight::MEDIUM).child(drill.title()))
                            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(summary)),
                    )
                    .child(Button::new(drill.as_str()).primary().small().label("Start").on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.open = Some(OpenDrill::new(drill, window, cx));
                            cx.notify();
                        },
                    )))
            })
            .collect();

        page("Drills", "Quick, focused practice on tricky vocabulary.", cx)
            .child(GroupBox::new().title("Available drills").children(entries))
    }
}

impl Render for DrillsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = &self.open else {
            return self.render_list(cx);
        };

        v_flex()
            .size_full()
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
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(open.drill().title())),
            )
            .child(div().flex_1().min_h_0().overflow_hidden().key_context(CONTEXT).child(open.view()))
    }
}
