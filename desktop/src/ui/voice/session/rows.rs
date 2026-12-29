//! The turn rows: the Partner's replies with Replay and Slower, and the learner's
//! transcripts with their corrections below.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    bubble::{Bubble, BubbleContent, BubbleVariant},
    button::{Button, ButtonVariants as _},
    h_flex,
    message::{Message, MessageAlignment, MessageContent, MessageFooter},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::VoiceView;
use crate::chat::transcript::{ChatMessage, FeedbackState, Kind, Reply};
use crate::ui::chat::{feedback, kit};
use crate::ui::kit as ui_kit;
use crate::ui::voice::VoiceSettings;
use crate::voice::turn::Phase;

impl VoiceView {
    pub(super) fn render_row(&mut self, index: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(message) = self.transcript.messages.get(index) else { return div().into_any_element() };
        let row = div().id(("voice-row", message.key)).px_4();
        match &message.kind {
            Kind::Partner { reply, interrupted } => self.render_partner(row, message, reply, *interrupted, cx),
            Kind::Learner(state) => self.render_learner(row, message, state, cx),
        }
    }

    fn render_partner(
        &self,
        row: Stateful<Div>,
        message: &ChatMessage,
        reply: &Reply,
        interrupted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = message.key;
        let muted = cx.theme().muted_foreground;
        let speaking = self.speaking == Some(key);
        let hide = cx.global::<VoiceSettings>().hide_text && speaking;
        let pace = cx.global::<VoiceSettings>().pace;

        let body: AnyElement = match reply {
            Reply::Pending => div().text_color(muted).child("…").into_any_element(),
            _ if hide => h_flex()
                .gap_2()
                .text_color(muted)
                .child(Icon::new(IconName::Play).xsmall())
                .child("Listening…")
                .into_any_element(),
            _ => div().child(message.text.clone()).into_any_element(),
        };

        let footer: Option<AnyElement> = match reply {
            Reply::Pending => None,
            Reply::Failed(error) => {
                let retry = cx.listener(move |this, _, _, cx| this.retry_reply(key, cx));
                Some(kit::reply_failed(("voice-retry-reply", key), error, retry, cx).into_any_element())
            }
            Reply::Done => {
                let can_replay = matches!(self.phase, Phase::Idle | Phase::Speaking);
                // While this turn plays, the footer has Stop.
                let replay = (!speaking).then(|| {
                    Button::new(("voice-replay", key))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Play)
                        .label("Replay")
                        .disabled(!can_replay)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.replay(key, cx.global::<VoiceSettings>().pace, cx);
                            this.focus_handle.focus(window, cx);
                        }))
                });
                let slower =
                    Button::new(("voice-slower", key)).ghost().xsmall().label("Slower").disabled(!can_replay).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.replay(key, pace.slower(), cx);
                            this.focus_handle.focus(window, cx);
                        }),
                    );
                Some(
                    h_flex()
                        .gap_1()
                        .children(replay)
                        .child(slower)
                        .when(interrupted, |this| this.child(div().text_xs().text_color(muted).child("Interrupted")))
                        .into_any_element(),
                )
            }
        };

        let mut row_message = Message::new()
            .alignment(MessageAlignment::Start)
            .content(MessageContent::new().bubble(Bubble::new().with_variant(BubbleVariant::Secondary).child(body)));
        if let Some(footer) = footer {
            row_message = row_message.footer(MessageFooter::new().child(footer));
        }
        row.child(row_message).into_any_element()
    }

    fn render_learner(
        &self,
        row: Stateful<Div>,
        message: &ChatMessage,
        state: &FeedbackState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = message.key;
        let muted = cx.theme().muted_foreground;
        let located = match state {
            FeedbackState::Ready(located) | FeedbackState::Explaining { located, .. } => Some(located.as_ref()),
            _ => None,
        };
        let text = feedback::learner_text(("voice-learner-text", key), &message.text, located, cx);

        let card: AnyElement = match state {
            FeedbackState::Pending => div().text_color(muted).child("Checking…").into_any_element(),
            FeedbackState::Failed(_) => {
                let retry = cx.listener(move |this, _, _, cx| this.retry_feedback(key, cx));
                kit::feedback_failed(("voice-retry-feedback", key), retry, cx).into_any_element()
            }
            FeedbackState::Ready(located) | FeedbackState::Explaining { located, .. } => {
                let verdict = match state {
                    FeedbackState::Explaining { left, .. } => kit::explaining_line(*left, cx),
                    _ => kit::verdict_line(&located.feedback, cx),
                };
                if located.feedback.issues.is_empty() && matches!(state, FeedbackState::Ready(_)) {
                    verdict.into_any_element()
                } else {
                    let cards = located.feedback.issues.iter().enumerate().map(|(ix, issue)| {
                        let practise = kit::practise_button(("voice-practise", key * 100 + ix as u64), issue, cx);
                        feedback::issue_card(issue, practise, cx)
                    });
                    v_flex()
                        .gap_2()
                        .w(px(420.))
                        .max_w_full()
                        .child(verdict)
                        .children(cards)
                        .child(ui_kit::detail(
                            "Corrected",
                            div().text_sm().child(located.feedback.corrected.clone()),
                            cx,
                        ))
                        .into_any_element()
                }
            }
        };

        row.child(
            Message::new()
                .alignment(MessageAlignment::End)
                .content(MessageContent::new().bubble(
                    Bubble::new().with_variant(BubbleVariant::Tinted).content(BubbleContent::new().child(text)),
                ))
                .footer(MessageFooter::new().child(card)),
        )
        .into_any_element()
    }
}
