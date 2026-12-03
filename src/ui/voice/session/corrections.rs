//! The Corrections panel: every issue the Tutor found in the chat, newest first.

use gpui_kit::component::{ActiveTheme as _, h_flex, switch::Switch, v_flex};
use gpui_kit::*;

use super::VoiceView;
use crate::chat::transcript::{FeedbackState, Kind};
use crate::ui::chat::{ChatSettings, feedback, kit};

const PANEL_WIDTH: Pixels = px(340.);

impl VoiceView {
    pub(super) fn corrections_count(&self) -> usize {
        self.transcript
            .messages
            .iter()
            .map(|message| match &message.kind {
                Kind::Learner(FeedbackState::Ready(located)) => located.feedback.issues.len(),
                _ => 0,
            })
            .sum()
    }

    pub(super) fn render_corrections(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let english = cx.global::<ChatSettings>().english;
        let muted = cx.theme().muted_foreground;
        let mut entries: Vec<AnyElement> = Vec::new();
        for message in self.transcript.messages.iter().rev() {
            let Kind::Learner(FeedbackState::Ready(located)) = &message.kind else { continue };
            for (ix, issue) in located.feedback.issues.iter().enumerate() {
                let id = ("voice-practise", (message.key + 1_000_000) * 100 + ix as u64);
                let practise = kit::practise_button(id, issue, cx);
                entries.push(feedback::issue_card(issue, english, practise, cx).into_any_element());
            }
        }
        if entries.is_empty() {
            entries.push(div().text_sm().text_color(muted).child("No corrections yet.").into_any_element());
        }
        v_flex()
            .id("voice-corrections-panel")
            .w(PANEL_WIDTH)
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(cx.theme().border)
            .p_4()
            .gap_3()
            .child(
                h_flex().justify_between().child(div().font_weight(FontWeight::SEMIBOLD).child("Corrections")).child(
                    Switch::new("voice-explanations-in-english")
                        .label("English")
                        .checked(english)
                        .tooltip("Show explanations in English")
                        .on_click(cx.listener(|_, checked: &bool, _, cx| {
                            cx.global_mut::<ChatSettings>().english = *checked;
                            cx.notify();
                        })),
                ),
            )
            .children(entries)
    }
}
