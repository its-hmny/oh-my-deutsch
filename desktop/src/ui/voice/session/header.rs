//! The header: back, title and level, the Corrections toggle, and the toolbar
//! (pace, voice, hide text).

use gpui_kit::component::{
    ActiveTheme as _, Selectable as _, Sizable as _,
    button::{Button, ButtonGroup, ButtonVariants as _},
    h_flex,
    switch::Switch,
    v_flex,
};
use gpui_kit::*;

use super::{Load, VoiceView};
use crate::ui::chat::{ConversationEvent, kit};
use crate::ui::voice::{VoiceSettings, installed_voices};
use crate::voice::models::Model;
use crate::voice::tts::Pace;

impl VoiceView {
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let settings = cx.global::<VoiceSettings>();
        let (pace, hide_text, chosen) = (settings.pace, settings.hide_text, settings.voice);

        // 0.7× is left to "Slower", which plays one turn two steps down.
        let paces = &Pace::ALL[1..];
        let pace_group = ButtonGroup::new("voice-pace")
            .outline()
            .xsmall()
            .children(paces.iter().map(|p| Button::new(p.label).label(p.label).selected(*p == pace)))
            .on_click(cx.listener(|_, clicked: &Vec<usize>, _, cx| {
                if let Some(pace) = clicked.first().and_then(|&ix| Pace::ALL[1..].get(ix)) {
                    crate::ui::voice::update_settings(cx, |settings| settings.pace = *pace);
                    cx.notify();
                }
            }));

        let voices = installed_voices(cx);
        let loaded = match &self.voice {
            Load::Ready((id, _)) => Some(*id),
            _ => None,
        };
        let voice_group = (voices.len() > 1).then(|| {
            let names: Vec<&'static Model> = voices.clone();
            ButtonGroup::new("voice-voice")
                .outline()
                .xsmall()
                .children(voices.iter().map(|voice| {
                    let name = voice.title.split(' ').next().unwrap_or(voice.title);
                    Button::new(voice.id).label(name).selected(loaded.unwrap_or(chosen) == voice.id)
                }))
                .on_click(cx.listener(move |this, clicked: &Vec<usize>, _, cx| {
                    if let Some(voice) = clicked.first().and_then(|&ix| names.get(ix)) {
                        this.choose_voice(voice, cx);
                    }
                }))
        });

        let corrections = self.corrections_count();
        let goal = self.transcript.goal.map(|goal| format!("Ziel: {goal}")).unwrap_or_default();
        let back = cx.listener(|_, _, _, cx| cx.emit(ConversationEvent::Close));
        v_flex()
            .px_4()
            .py_2()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                kit::title_row("back-to-voice-chats", &self.transcript, back).child(div().flex_1()).child(
                    Button::new("voice-corrections")
                        .ghost()
                        .small()
                        .label(format!("Corrections ({corrections})"))
                        .selected(self.show_corrections)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_corrections = !this.show_corrections;
                            cx.notify();
                        })),
                ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .pl_2()
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(muted).child(goal))
                    .child(h_flex().gap_2().child(div().text_sm().text_color(muted).child("Pace")).child(pace_group))
                    .children(voice_group)
                    .child(
                        Switch::new("voice-hide-text")
                            .label("Hide text")
                            .checked(hide_text)
                            .tooltip("Listening practice: show the Partner's words after they're spoken")
                            .on_click(cx.listener(|_, checked: &bool, _, cx| {
                                crate::ui::voice::update_settings(cx, |settings| settings.hide_text = *checked);
                                cx.notify();
                            })),
                    ),
            )
    }
}
