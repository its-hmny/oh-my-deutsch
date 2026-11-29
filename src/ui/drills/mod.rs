//! Drills section: a list of drills with progress, and the open drill's view.
//!
//! Each drill lives in its own submodule and exposes a view entity with
//! `new(window, cx)`. Drills read content via `crate::content::get()` and
//! progress via the `Store` global.

mod articles;
mod irregular_verbs;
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

pub struct DrillsPane {
    open: Option<OpenDrill>,
}

impl DrillsPane {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { open: None }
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
                    .child(
                        Button::new(drill.as_str())
                            .primary()
                            .small()
                            .label("Start")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open = Some(OpenDrill::new(drill, window, cx));
                                cx.notify();
                            })),
                    )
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
                    .pt_4()
                    .gap_2()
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
            .child(div().flex_1().child(open.view()))
    }
}

/// Placeholder body for a drill whose UI hasn't been built yet.
fn coming_soon(drill: Drill, cx: &App) -> Div {
    page(
        drill.title(),
        format!("{} items loaded. The exercise UI is coming soon.", drill.item_count()),
        cx,
    )
}
