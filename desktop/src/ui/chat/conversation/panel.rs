//! The Feedback panel beside the messages: the chosen learner message's
//! corrections, and the "Wie sagt man…?" questions below them.

use gpui_kit::component::{ActiveTheme as _, Sizable as _, input::Input, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{ConversationView, HelpAnswer};
use crate::chat::transcript::{FeedbackState, Kind};
use crate::ui::chat::feedback;
use crate::ui::chat::kit::{explaining_line, practise_button};
use crate::ui::kit;

const PANEL_WIDTH: Pixels = px(340.);

impl ConversationView {
    /// The learner message the Feedback panel shows.
    fn shown_key(&self) -> Option<u64> {
        self.selected
            .or_else(|| self.transcript.messages.iter().rev().find(|message| !message.is_partner()).map(|m| m.key))
    }

    pub(super) fn render_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let shown = self.shown_key().and_then(|key| self.transcript.messages.iter().find(|message| message.key == key));

        let body: AnyElement = match shown.map(|message| (message, &message.kind)) {
            None => div().text_sm().text_color(muted).child("Write a message to get feedback.").into_any_element(),
            Some((_, Kind::Learner(FeedbackState::Pending))) => {
                div().text_sm().text_color(muted).child("Checking…").into_any_element()
            }
            Some((_, Kind::Learner(FeedbackState::Failed(error)))) => {
                div().text_sm().text_color(muted).child(format!("Feedback unavailable. {error}")).into_any_element()
            }
            Some((message, Kind::Learner(state @ (FeedbackState::Ready(_) | FeedbackState::Explaining { .. })))) => {
                let (located, left) = match state {
                    FeedbackState::Explaining { located, left } => (located, *left),
                    FeedbackState::Ready(located) => (located, 0),
                    _ => unreachable!("matched above"),
                };
                let judgement: AnyElement = if left > 0 {
                    explaining_line(left, cx).text_sm().into_any_element()
                } else {
                    let (icon, color, title) = feedback::verdict(&located.feedback, cx);
                    kit::judgement(icon, color, title).into_any_element()
                };
                let cards = located.feedback.issues.iter().enumerate().map(|(ix, issue)| {
                    let practise = practise_button(("practise", message.key * 100 + ix as u64), issue, cx);
                    feedback::issue_card(issue, practise, cx)
                });
                let feedback = &located.feedback;
                v_flex()
                    .gap_3()
                    .child(judgement)
                    .child(kit::detail("You wrote", div().text_sm().child(message.text.clone()), cx))
                    .children(cards)
                    .when(!feedback.issues.is_empty() || left > 0, |this| {
                        this.child(kit::detail("Corrected", div().text_sm().child(feedback.corrected.clone()), cx))
                    })
                    .children(
                        feedback
                            .natural
                            .clone()
                            .map(|natural| kit::detail("More natural", div().text_sm().child(natural), cx)),
                    )
                    .into_any_element()
            }
            Some((_, Kind::Partner { .. })) => div().into_any_element(),
        };

        v_flex()
            .id("feedback-panel")
            .w(PANEL_WIDTH)
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(cx.theme().border)
            .p_4()
            .gap_4()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Feedback"))
            .child(body)
            .child(self.render_help(cx))
    }

    fn render_help(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let entries = self.helps.iter().map(|entry| {
            let answer: AnyElement = match &entry.answer {
                HelpAnswer::Pending => div().text_color(muted).child("…").into_any_element(),
                HelpAnswer::Failed(error) => {
                    div().text_color(cx.theme().danger).child(format!("No answer. {error}")).into_any_element()
                }
                HelpAnswer::Ready(help) => {
                    let note = help.note_en.clone();
                    v_flex()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(help.german.clone()))
                        .children(note.map(|note| div().text_xs().text_color(muted).child(note)))
                        .into_any_element()
                }
            };
            v_flex()
                .id(("help", entry.key))
                .gap_0p5()
                .text_sm()
                .child(div().text_color(muted).child(format!("“{}”", entry.question)))
                .child(answer)
        });

        v_flex()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Wie sagt man…?"))
            .child(Input::new(&self.help_input).small().disabled(self.transcript.conversation.is_none()))
            .children(entries)
    }
}
