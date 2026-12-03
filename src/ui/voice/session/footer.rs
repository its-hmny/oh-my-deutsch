//! The footer, which follows the turn's phase: the mic and its hint, the
//! waveform while recording, the transcript to review, Stop while speaking, and
//! microphone errors.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    speech::{SpeechError, SpeechWaveform},
    spinner::Spinner,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Load, VoiceView};
use crate::chat::Status;
use crate::ui::kit;
use crate::voice::turn::{Input as TurnInput, Phase};

/// System Settings › Privacy & Security › Microphone.
const MICROPHONE_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";

impl VoiceView {
    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let hint = |text: &'static str| div().text_sm().text_color(muted).child(text);
        let mic = Button::new("voice-mic")
            .icon(IconName::Mic)
            .when(self.phase == Phase::Recording, |button| button.primary())
            .disabled(!self.can_talk() && self.phase != Phase::Recording)
            .tooltip("Hold Space to talk")
            .on_click(cx.listener(|this, _, window, cx| this.click_mic(window, cx)));

        let body: AnyElement = if let Some(error) = &self.mic_error {
            self.render_mic_error(error, cx).into_any_element()
        } else {
            match self.phase {
                Phase::Idle if matches!(self.stt_load, Load::Loading) => h_flex()
                    .gap_3()
                    .child(mic)
                    .child(Spinner::new().small())
                    .child(hint("Loading speech recognition…"))
                    .into_any_element(),
                Phase::Idle => h_flex()
                    .gap_3()
                    .child(mic)
                    .child(
                        h_flex()
                            .gap_1()
                            .text_sm()
                            .text_color(muted)
                            .child("Hold")
                            .child(kit::kbd("space"))
                            .child("to speak"),
                    )
                    .into_any_element(),
                Phase::Recording => h_flex()
                    .gap_3()
                    .child(mic)
                    .child(SpeechWaveform::new(&self.speech).liquid().flex_1().min_w_0())
                    .child(hint("Release to finish · Esc to cancel"))
                    .into_any_element(),
                Phase::Transcribing => {
                    h_flex().gap_3().child(Spinner::new().small()).child(hint("Transcribing…")).into_any_element()
                }
                Phase::Review => self.render_review(cx).into_any_element(),
                Phase::Waiting => h_flex()
                    .gap_3()
                    .child(Spinner::new().small())
                    .child(hint("Thinking…"))
                    .child(div().flex_1())
                    .child(hint("Space to interrupt"))
                    .into_any_element(),
                Phase::Speaking => h_flex()
                    .gap_3()
                    .child(Icon::new(IconName::Play).small().text_color(cx.theme().primary))
                    .child(hint("Speaking…"))
                    .child(div().flex_1())
                    .child(hint("Space to interrupt"))
                    .child(
                        Button::new("voice-stop-speaking")
                            .outline()
                            .small()
                            .icon(IconName::Square)
                            .label("Stop")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.input(TurnInput::Escape, window, cx);
                            })),
                    )
                    .into_any_element(),
            }
        };

        v_flex()
            .gap_2()
            .p_3()
            .min_h(px(64.))
            .justify_center()
            .border_t_1()
            .border_color(cx.theme().border)
            .when(self.transcript.status == Status::Retrying, |this| this.child(hint("Retrying…")))
            .children(self.notice.clone().map(|notice| div().text_sm().text_color(cx.theme().warning).child(notice)))
            .child(body)
    }

    fn render_review(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.review)))
                    .child(
                        Button::new("voice-send")
                            .primary()
                            .label("Send")
                            .child(kit::kbd("enter"))
                            .disabled(!self.can_send(cx))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.input(TurnInput::Send, window, cx);
                            })),
                    )
                    .child(Button::new("voice-discard").ghost().label("Discard").child(kit::kbd("escape")).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.input(TurnInput::Escape, window, cx);
                        }),
                    )),
            )
            .child(
                h_flex()
                    .justify_between()
                    .text_xs()
                    .text_color(muted)
                    .child("Fix what was misheard, not your grammar.")
                    .child(h_flex().gap_1().child("Hold").child(kit::kbd("space")).child("to re-record")),
            )
    }

    fn render_mic_error(&self, error: &SpeechError, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, settings) = match error {
            SpeechError::PermissionDenied => (
                "Microphone access is off. Turn it on in System Settings › Privacy & Security › Microphone."
                    .to_string(),
                true,
            ),
            SpeechError::NoInputDevice => ("No microphone found.".to_string(), false),
            other => (format!("Recording failed: {other}."), false),
        };
        h_flex()
            .gap_3()
            .child(div().flex_1().text_sm().text_color(cx.theme().danger).child(text))
            .when(settings, |this| {
                this.child(
                    Button::new("voice-open-settings")
                        .small()
                        .label("Open System Settings")
                        .on_click(|_, _, cx| cx.open_url(MICROPHONE_SETTINGS)),
                )
            })
            .child(Button::new("voice-mic-retry").small().label("Try again").on_click(cx.listener(
                |this, _, window, cx| {
                    this.mic_error = None;
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                },
            )))
    }
}
