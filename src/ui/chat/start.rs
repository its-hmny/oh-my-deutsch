//! The start screen's two cards: the new-chat form, and the past chats to resume or delete.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonGroup, ButtonVariants as _},
    checkbox::Checkbox,
    group_box::GroupBox,
    h_flex, v_flex,
};
use gpui_kit::*;

use super::{ChatPane, ChatSettings, ModeChoice, Opening};
use crate::chat::Mode;
use crate::content::{self, Level};
use crate::store::Store;
use crate::ui::kit::kbd;

impl ChatPane {
    pub(super) fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;

        let levels = ButtonGroup::new("chat-level")
            .outline()
            .small()
            .children(
                Level::ALL.map(|level| Button::new(level.as_str()).label(level.as_str()).selected(self.level == level)),
            )
            .on_click(cx.listener(|this, clicked: &Vec<usize>, _, cx| {
                if let Some(level) = clicked.first().and_then(|&ix| Level::ALL.get(ix)) {
                    this.level = *level;
                    cx.notify();
                }
            }));

        let modes = ButtonGroup::new("chat-mode")
            .outline()
            .small()
            .children(
                ModeChoice::ALL.map(|mode| Button::new(mode.label()).label(mode.label()).selected(self.mode == mode)),
            )
            .on_click(cx.listener(|this, clicked: &Vec<usize>, _, cx| {
                if let Some(mode) = clicked.first().and_then(|&ix| ModeChoice::ALL.get(ix)) {
                    if this.mode != *mode {
                        this.mode = *mode;
                        this.topic = None;
                    }
                    cx.notify();
                }
            }));

        let content = content::get();
        let cards: Vec<(String, String, Level)> = match self.mode {
            ModeChoice::Topic => content.topics.iter().map(|t| (t.key.clone(), t.title.clone(), t.level)).collect(),
            ModeChoice::RolePlay => {
                content.scenarios.iter().map(|s| (s.key.clone(), s.title.clone(), s.level)).collect()
            }
            _ => Vec::new(),
        };
        let cards = cards.into_iter().filter(|(_, _, level)| *level <= self.level).map(|(key, title, _)| {
            let selected = self.topic.as_deref() == Some(key.as_str());
            Button::new(SharedString::from(format!("topic-{key}"))).outline().label(title).selected(selected).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.topic = Some(key.clone());
                    cx.notify();
                }),
            )
        });

        let topic_row: AnyElement = match self.mode {
            ModeChoice::Free => div()
                .text_sm()
                .text_color(muted)
                .child("No fixed topic: talk about whatever you like.")
                .into_any_element(),
            ModeChoice::OfTheDay => {
                let today = self.chosen_mode().map_or("Nothing at this level yet.", Mode::title);
                div().text_sm().child(format!("Today: {today}")).into_any_element()
            }
            ModeChoice::Topic | ModeChoice::RolePlay => h_flex().gap_2().flex_wrap().children(cards).into_any_element(),
        };

        let focus = (!self.focus.is_empty()).then(|| {
            let english = cx.global::<ChatSettings>().english;
            h_flex().gap_4().flex_wrap().children(self.focus.iter().enumerate().map(|(ix, (category, count, on))| {
                let label = if english { category.label_en() } else { category.label() };
                Checkbox::new(("chat-focus", ix)).label(format!("{label} ({count}×)")).checked(*on).on_click(
                    cx.listener(move |this, checked: &bool, _, cx| {
                        if let Some(entry) = this.focus.get_mut(ix) {
                            entry.2 = *checked;
                        }
                        cx.notify();
                    }),
                )
            }))
        });

        let field = |label: &'static str, control: AnyElement| {
            v_flex().gap_1p5().child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label)).child(control)
        };

        GroupBox::new().title("New conversation").child(
            v_flex()
                .gap_4()
                .child(field("Level", levels.into_any_element()))
                .child(field("Mode", modes.into_any_element()))
                .child(field(if self.mode == ModeChoice::RolePlay { "Scenario" } else { "Topic" }, topic_row))
                .children(focus.map(|focus| field("Practise my recurring mistakes", focus.into_any_element())))
                .child(
                    h_flex().justify_end().child(
                        Button::new("start-chat")
                            .primary()
                            .label("Start")
                            .child(kbd("enter"))
                            .disabled(self.chosen_mode().is_none() || !self.models_ready(cx))
                            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx))),
                    ),
                ),
        )
    }

    pub(super) fn render_recent(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let now = cx.global::<Store>().now();
        let rows: Vec<AnyElement> = if self.recent.is_empty() {
            vec![div().text_sm().text_color(muted).child("No chats yet.").into_any_element()]
        } else {
            self.recent
                .iter()
                .map(|summary| {
                    let resume = summary.clone();
                    let delete = summary.clone();
                    let meta = format!(
                        "{} · {} · {} · {} · {}",
                        ModeChoice::from_stored(&summary.mode),
                        summary.level,
                        relative_day(now, summary.updated_at),
                        plural(summary.turns, "message", "messages"),
                        plural(summary.issues, "issue", "issues"),
                    );
                    h_flex()
                        .id(("chat-recent", summary.id as u64))
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().font_weight(FontWeight::MEDIUM).child(summary.title.clone()))
                                .child(div().text_sm().text_color(muted).child(meta)),
                        )
                        .child(
                            Button::new(("resume-chat", summary.id as u64))
                                .small()
                                .label("Resume")
                                .disabled(!self.models_ready(cx))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_view(Opening::Resume(resume.clone()), window, cx)
                                })),
                        )
                        .child(
                            Button::new(("delete-chat", summary.id as u64))
                                .ghost()
                                .small()
                                .icon(IconName::Delete)
                                .tooltip("Delete chat")
                                .on_click(
                                    cx.listener(move |this, _, window, cx| this.confirm_delete(&delete, window, cx)),
                                ),
                        )
                        .into_any_element()
                })
                .collect()
        };
        GroupBox::new().title("Recent").child(v_flex().gap_3().children(rows))
    }
}

fn plural(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn relative_day(now: i64, at: i64) -> String {
    const DAY: i64 = 24 * 60 * 60;
    match now.div_euclid(DAY) - at.div_euclid(DAY) {
        ..=0 => "today".to_string(),
        1 => "yesterday".to_string(),
        days => format!("{days} days ago"),
    }
}
