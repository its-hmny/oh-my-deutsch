//! The message rows: the Partner's replies as they stream in, and the learner's
//! messages with their mistakes underlined and the verdict below.

use gpui_kit::component::{
    ActiveTheme as _,
    bubble::{Bubble, BubbleContent, BubbleVariant},
    message::{Message, MessageAlignment, MessageContent, MessageFooter},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ConversationView;
use crate::chat::transcript::{FeedbackState, Kind, Reply};
use crate::ui::chat::{feedback, kit};

impl ConversationView {
    pub(super) fn render_row(&mut self, index: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(message) = self.transcript.messages.get(index) else { return div().into_any_element() };
        let key = message.key;
        let row = div().id(("chat-row", key)).px_4();

        match &message.kind {
            Kind::Partner { reply, .. } => {
                let muted = cx.theme().muted_foreground;
                let body: AnyElement = match reply {
                    Reply::Pending if message.text.is_empty() => div().text_color(muted).child("…").into_any_element(),
                    Reply::Pending => div().child(format!("{}▍", message.text)).into_any_element(),
                    _ => div().child(message.text.clone()).into_any_element(),
                };
                let mut row_message = Message::new().alignment(MessageAlignment::Start).content(
                    MessageContent::new().bubble(Bubble::new().with_variant(BubbleVariant::Secondary).child(body)),
                );
                if let Reply::Failed(error) = reply {
                    let retry = cx.listener(move |this, _, _, cx| this.retry_reply(key, cx));
                    row_message = row_message.footer(MessageFooter::new().child(kit::reply_failed(
                        ("retry-reply", key),
                        error,
                        retry,
                        cx,
                    )));
                }
                row.child(row_message).into_any_element()
            }
            Kind::Learner(state) => {
                let located = match state {
                    FeedbackState::Ready(located) | FeedbackState::Explaining { located, .. } => Some(located.as_ref()),
                    _ => None,
                };
                // Outlined only when picked, not while the panel just follows the latest message.
                let selected = self.selected == Some(key);
                let text = div()
                    .id(("learner-bubble", key))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(key);
                        cx.notify();
                    }))
                    .child(feedback::learner_text(("learner-text", key), &message.text, located, cx));
                let content = BubbleContent::new()
                    .when(selected, |content| content.border_1().border_color(cx.theme().ring))
                    .child(text);
                let footer = self.render_verdict_line(key, state, cx);
                row.child(
                    Message::new()
                        .alignment(MessageAlignment::End)
                        .content(
                            MessageContent::new()
                                .bubble(Bubble::new().with_variant(BubbleVariant::Tinted).content(content)),
                        )
                        .footer(MessageFooter::new().child(footer)),
                )
                .into_any_element()
            }
        }
    }

    fn render_verdict_line(&self, key: u64, state: &FeedbackState, cx: &mut Context<Self>) -> AnyElement {
        match state {
            FeedbackState::Pending => {
                div().text_color(cx.theme().muted_foreground).child("Checking…").into_any_element()
            }
            FeedbackState::Explaining { left, .. } => kit::explaining_line(*left, cx).into_any_element(),
            FeedbackState::Ready(located) => kit::verdict_line(&located.feedback, cx).into_any_element(),
            FeedbackState::Failed(_) => {
                let retry = cx.listener(move |this, _, _, cx| this.retry_feedback(key, cx));
                kit::feedback_failed(("retry-feedback", key), retry, cx).into_any_element()
            }
        }
    }
}
