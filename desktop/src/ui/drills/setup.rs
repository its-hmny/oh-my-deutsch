//! The setup screen shown before a drill: level, the drill's own filters and
//! the session length, with a live count of the matching items.
//!
//! It renders any [`Catalog`], so a drill only declares its facets. Enter (or
//! Start session) emits [`StartDrill`]; the pane saves the setup and opens the drill.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonGroup, ButtonVariants as _},
    group_box::GroupBox,
    h_flex, v_flex,
};
use gpui_kit::*;

use super::NewSession;
use super::kit::{self, kbd};
use crate::content::Level;
use crate::practice::Drill;
use crate::practice::setup::{self, Catalog, Facet, LENGTHS, Setup};
use crate::store::Store;

/// Emitted when the learner starts a session with this setup.
pub struct StartDrill(pub Setup);

pub struct SetupView {
    drill: Drill,
    catalog: Catalog,
    setup: Setup,
    focus_handle: FocusHandle,
}

impl EventEmitter<StartDrill> for SetupView {}

impl SetupView {
    pub fn new(drill: Drill, catalog: Catalog, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let setup = setup::load(cx.global::<Store>(), drill, &catalog);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        Self { drill, catalog, setup, focus_handle }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if !self.setup.keys(&self.catalog).is_empty() {
            cx.emit(StartDrill(self.setup.clone()));
        }
    }

    fn on_start(&mut self, _: &NewSession, _: &mut Window, cx: &mut Context<Self>) {
        self.start(cx);
    }

    fn render_levels(&self, cx: &mut Context<Self>) -> AnyElement {
        let group = ButtonGroup::new("setup-level")
            .outline()
            .small()
            .children(Level::ALL.map(|level| {
                Button::new(level.as_str())
                    .label(level.as_str())
                    .tab_stop(false)
                    .selected(self.setup.max_level == level)
            }))
            .on_click(cx.listener(|this, clicked: &Vec<usize>, _, cx| {
                if let Some(level) = clicked.first().and_then(|&ix| Level::ALL.get(ix)) {
                    this.setup.max_level = *level;
                    cx.notify();
                }
            }));
        let lessons = setup::lesson_level(cx.global::<Store>());
        let description =
            format!("Practise items up to and including this level. Your lessons have reached {}.", lessons.as_str());
        v_flex()
            .gap_2()
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(description))
            .child(group)
            .into_any_element()
    }

    fn render_facet(&self, ix: usize, facet: &Facet, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.setup.selected(facet.id);
        if facet.multiple {
            // Toggle chips after an "All" chip; none selected means all.
            let all = Button::new(("facet-all", ix))
                .outline()
                .small()
                .tab_stop(false)
                .label("All")
                .selected(selected.is_empty())
                .on_click(cx.listener(move |this, _, _, cx| this.choose(ix, None, cx)));
            let chips = facet.options.iter().map(|option| {
                let id = option.id;
                Button::new(SharedString::from(format!("facet-{ix}-{id}")))
                    .outline()
                    .small()
                    .tab_stop(false)
                    .label(option.label)
                    .selected(selected.iter().any(|s| s == id))
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(ix, Some(id), cx)))
            });
            return h_flex().gap_2().flex_wrap().child(all).children(chips).into_any_element();
        }

        let ids: Vec<Option<&'static str>> =
            std::iter::once(None).chain(facet.options.iter().map(|option| Some(option.id))).collect();
        let labels = std::iter::once("All").chain(facet.options.iter().map(|option| option.label));
        ButtonGroup::new(("facet", ix))
            .outline()
            .small()
            .children(ids.iter().zip(labels).map(|(&id, label)| {
                let is_selected = match id {
                    None => selected.is_empty(),
                    Some(id) => selected.iter().any(|s| s == id),
                };
                Button::new(SharedString::from(label)).label(label).tab_stop(false).selected(is_selected)
            }))
            .on_click(cx.listener(move |this, clicked: &Vec<usize>, _, cx| {
                if let Some(&id) = clicked.first().and_then(|&choice| ids.get(choice)) {
                    this.choose(ix, id, cx);
                }
            }))
            .into_any_element()
    }

    fn choose(&mut self, facet: usize, option: Option<&str>, cx: &mut Context<Self>) {
        if let Some(facet) = self.catalog.facets.get(facet) {
            self.setup.choose(facet, option);
            cx.notify();
        }
    }

    fn render_lengths(&self, cx: &mut Context<Self>) -> AnyElement {
        ButtonGroup::new("setup-length")
            .outline()
            .small()
            .children(LENGTHS.map(|length| {
                Button::new(("length", length))
                    .label(length.to_string())
                    .tab_stop(false)
                    .selected(self.setup.length == length)
            }))
            .on_click(cx.listener(|this, clicked: &Vec<usize>, _, cx| {
                if let Some(length) = clicked.first().and_then(|&ix| LENGTHS.get(ix)) {
                    this.setup.length = *length;
                    cx.notify();
                }
            }))
            .into_any_element()
    }
}

impl Render for SetupView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let keys = self.setup.keys(&self.catalog);
        let counts = setup::counts(cx.global::<Store>(), self.drill, &keys).unwrap_or_default();
        let status = if self.catalog.items.is_empty() && self.drill == Drill::LessonReview {
            "Finish a lesson's exercises first: the review draws on the lessons you've done.".to_string()
        } else if keys.is_empty() {
            "Nothing matches. Pick a higher level or more options.".to_string()
        } else {
            let length = self.setup.length.min(keys.len());
            format!(
                "{} of {} items match · {} due · {length} in this session",
                keys.len(),
                self.catalog.items.len(),
                counts.due
            )
        };

        let field = |label: &'static str, control: AnyElement| {
            v_flex().gap_1p5().child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label)).child(control)
        };
        let facets: Vec<_> = self
            .catalog
            .facets
            .iter()
            .enumerate()
            .map(|(ix, facet)| field(facet.label, self.render_facet(ix, facet, cx)))
            .collect();

        let body = v_flex()
            .gap_6()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Set up a session"))
                    .child(
                        div().text_sm().text_color(muted).child("Choose what to practise. Your choice is remembered."),
                    ),
            )
            .child(
                GroupBox::new().child(
                    v_flex()
                        .gap_4()
                        .child(field("Level", self.render_levels(cx)))
                        .children(facets)
                        .child(field("Session length", self.render_lengths(cx))),
                ),
            )
            .child(
                h_flex().gap_4().justify_between().child(div().text_sm().text_color(muted).child(status)).child(
                    Button::new("start-session")
                        .primary()
                        .tab_stop(false)
                        .icon(IconName::Play)
                        .label("Start session")
                        .child(kbd("enter"))
                        .disabled(keys.is_empty())
                        .on_click(cx.listener(|this, _, _, cx| this.start(cx))),
                ),
            );

        div().size_full().track_focus(&self.focus_handle).on_action(cx.listener(Self::on_start)).child(kit::frame(
            "drill-setup",
            None,
            body,
        ))
    }
}
