//! The push-to-talk turn: feeding keys, clicks and speech events to [`Phase`],
//! performing its effects, and sending the reviewed transcript.

use gpui_kit::component::speech::{SpeechEvent, SpeechState};
use gpui_kit::*;

use super::{Load, VoiceView};
use crate::store::Store;
use crate::ui::voice::VoiceSettings;
use crate::voice::turn::{Effect, Input as TurnInput, Phase};

impl VoiceView {
    // ── The turn ─────────────────────────────────────────────────────────

    /// Feeds `input` to the state machine and performs its effects.
    pub(super) fn feed(&mut self, input: TurnInput, cx: &mut Context<Self>) -> bool {
        let (phase, effects) = self.phase.on(input);
        let changed = phase != self.phase || !effects.is_empty();
        self.phase = phase;
        for effect in effects {
            self.perform(effect, cx);
        }
        if changed {
            cx.notify();
        }
        changed
    }

    /// Like [`Self::feed`], for inputs whose effects need the window.
    pub(super) fn input(&mut self, input: TurnInput, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if input == TurnInput::Send && !self.can_send(cx) {
            return false;
        }
        let discard = matches!(self.phase, Phase::Review) && matches!(input, TurnInput::Talk | TurnInput::Escape);
        let send = self.phase == Phase::Review && input == TurnInput::Send;
        if send {
            self.send(cx);
        }
        let changed = self.feed(input, cx);
        if discard || send {
            self.review.update(cx, |review, cx| review.set_value("", window, cx));
            self.focus_handle.focus(window, cx);
        }
        changed
    }

    fn perform(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::StartRecording => {
                self.notice = None;
                self.mic_error = None;
                self.speech.update(cx, |speech, cx| speech.start(cx));
            }
            Effect::StopRecording => self.speech.update(cx, |speech, cx| speech.stop(cx)),
            Effect::CancelRecording => self.speech.update(cx, |speech, cx| speech.cancel(cx)),
            // The view clears the field; it needs the window.
            Effect::Discard => {}
            Effect::NothingHeard => self.notice = Some("Didn't catch that. Hold Space and try again.".into()),
            // Sent in `input`, before the phase changed.
            Effect::Send => {}
            Effect::Interrupt => self.transcript.interrupt(),
            Effect::SpeakReply => {
                let messages = &self.transcript.messages;
                let key = messages.iter().rev().find(|message| message.is_partner()).map(|message| message.key);
                if let Some(key) = key {
                    self.play(key, cx.global::<VoiceSettings>().pace, cx);
                }
            }
            Effect::SpeakReplay => {
                if let Some((key, pace)) = self.replay.take() {
                    self.play(key, pace, cx);
                }
            }
            Effect::StopPlayback => self.stop_playback(cx),
        }
    }

    pub(super) fn can_send(&self, cx: &App) -> bool {
        self.phase == Phase::Review
            && !self.transcript.is_rate_limited()
            && !self.review.read(cx).value().trim().is_empty()
    }

    /// Sends the reviewed transcript, as the text chat sends a typed message.
    fn send(&mut self, cx: &mut Context<Self>) {
        let text = self.review.read(cx).value().trim().to_string();
        let Some(change) = self.transcript.send(cx.global_mut::<Store>(), text) else { return };
        self.sync(change, cx);
        self.scroller.update(cx, |state, cx| state.scroll_to_end(cx));
    }

    pub(super) fn on_speech(
        &mut self,
        _: &Entity<SpeechState>,
        event: &SpeechEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SpeechEvent::Started | SpeechEvent::Partial(_) => {}
            SpeechEvent::Final(text) => {
                let text = text.trim().to_string();
                let empty = text.is_empty();
                if !empty {
                    self.review.update(cx, |review, cx| review.set_value(text, window, cx));
                }
                self.feed(TurnInput::Heard { empty }, cx);
            }
            SpeechEvent::Cancelled => {
                self.feed(TurnInput::RecordingFailed, cx);
            }
            SpeechEvent::Error(error) => {
                self.mic_error = Some(error.clone());
                self.feed(TurnInput::RecordingFailed, cx);
            }
        }
    }

    // ── Keys ─────────────────────────────────────────────────────────────

    pub(super) fn editing(&self, window: &Window, cx: &App) -> bool {
        self.review.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Space, Enter and Esc, before any focused button sees them: a clicked
    /// button keeps focus and would otherwise take Space as a click.
    pub(super) fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let editing = self.editing(window, cx);
        let handled = match keystroke.key.as_str() {
            "space" if !editing => {
                if !event.is_held && self.phase.can_talk() && self.can_talk() {
                    self.input(TurnInput::Talk, window, cx);
                }
                true
            }
            "enter" if !editing => self.input(TurnInput::Send, window, cx),
            "escape" if editing => {
                self.focus_handle.focus(window, cx);
                true
            }
            "escape" => self.input(TurnInput::Escape, window, cx),
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }

    pub(super) fn on_key_up(&mut self, event: &KeyUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "space" && !self.editing(window, cx) && self.phase == Phase::Recording {
            self.input(TurnInput::Release, window, cx);
            cx.stop_propagation();
        }
    }

    /// Whether recording can start at all: the recognizer is loaded and the chat is running.
    pub(super) fn can_talk(&self) -> bool {
        matches!(self.stt_load, Load::Ready(())) && self.transcript.conversation.is_some()
    }

    pub(super) fn click_mic(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = if self.phase == Phase::Recording { TurnInput::Release } else { TurnInput::Talk };
        if input == TurnInput::Release || self.can_talk() {
            self.input(input, window, cx);
        }
        self.focus_handle.focus(window, cx);
    }
}
