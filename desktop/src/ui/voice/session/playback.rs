//! Loading the speech models, and speaking the Partner's replies: synthesis
//! into cached clips, playback, replays and stopping.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::*;

use super::{Load, VoiceView};
use crate::ui::voice::{VoiceSettings, installed_voices, models_root};
use crate::voice::models::Model;
use crate::voice::player::Clip;
use crate::voice::stt::Transcriber;
use crate::voice::timing;
use crate::voice::tts::{Pace, Synthesizer};
use crate::voice::turn::{Input as TurnInput, Phase};

impl VoiceView {
    // ── Models ───────────────────────────────────────────────────────────

    pub(super) fn load_transcriber(&mut self, cx: &mut Context<Self>) {
        let root = models_root(cx);
        self._loads.push(cx.spawn(async move |this, cx| {
            let start = Instant::now();
            let loaded = cx.background_spawn(async move { Transcriber::load(&root) }).await;
            timing::log_span("stt load", start);
            let _ = this.update(cx, |this, cx| {
                match loaded {
                    Ok(transcriber) => {
                        *this.transcriber.borrow_mut() = Some(Arc::new(transcriber));
                        this.stt_load = Load::Ready(());
                    }
                    Err(error) => this.stt_load = Load::Failed(error),
                }
                cx.notify();
            });
        }));
    }

    /// Loads the voice chosen in the settings, falling back to any installed voice.
    pub(super) fn load_voice(&mut self, cx: &mut Context<Self>) {
        let wanted = cx.global::<VoiceSettings>().voice;
        let installed = installed_voices(cx);
        let Some(model) = installed.iter().find(|voice| voice.id == wanted).or(installed.first()).copied() else {
            self.voice = Load::Failed("No voice is installed.".into());
            return;
        };
        if matches!(&self.voice, Load::Ready((id, _)) if *id == model.id) {
            return;
        }
        self.voice = Load::Loading;
        self.clips.clear();
        let root = models_root(cx);
        self._loads.push(cx.spawn(async move |this, cx| {
            let start = Instant::now();
            let loaded = cx.background_spawn(async move { Synthesizer::load(model, &root) }).await;
            timing::log_span("tts load", start);
            let _ = this.update(cx, |this, cx| {
                this.voice = match loaded {
                    Ok(synthesizer) => Load::Ready((model.id, Arc::new(synthesizer))),
                    Err(error) => Load::Failed(error),
                };
                // A reply that arrived while the voice was loading.
                if let Some(key) = this.speaking.filter(|_| this.phase == Phase::Speaking) {
                    this.play(key, cx.global::<VoiceSettings>().pace, cx);
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn choose_voice(&mut self, voice: &'static Model, cx: &mut Context<Self>) {
        crate::ui::voice::update_settings(cx, |settings| settings.voice = voice.id);
        self.load_voice(cx);
        cx.notify();
    }

    // ── Playback ─────────────────────────────────────────────────────────

    /// Speaks Partner message `key` at `pace`, from the cache when it was spoken before.
    pub(super) fn play(&mut self, key: u64, pace: Pace, cx: &mut Context<Self>) {
        self.stop_playback(cx);
        self.speaking = Some(key);
        self.remeasure_key(key, cx);
        let Load::Ready((_, synthesizer)) = &self.voice else {
            // Played once the voice has loaded; a failed voice just ends the turn.
            if matches!(self.voice, Load::Failed(_)) {
                self.speaking = None;
                self.feed(TurnInput::PlaybackEnded, cx);
            }
            return;
        };
        let clip = match self.clips.get(&(key, pace.label)) {
            Some(clip) if clip.is_complete() && !clip.is_cancelled() => clip.clone(),
            _ => {
                let messages = &self.transcript.messages;
                let Some(text) = messages.iter().find(|m| m.key == key).map(|m| m.text.clone()) else { return };
                let clip = Clip::new(synthesizer.sample_rate());
                self.clips.insert((key, pace.label), clip.clone());
                let (synthesizer, filling) = (synthesizer.clone(), clip.clone());
                cx.background_spawn(async move { synthesizer.speak(&text, pace.engine_speed(), &filling) }).detach();
                clip
            }
        };
        if let Err(error) = self.player.play(clip) {
            self.notice = Some(format!("Couldn't play audio ({error}).").into());
            self.speaking = None;
            self.feed(TurnInput::PlaybackEnded, cx);
            return;
        }
        // Watch for the end of playback.
        self._playback = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let playing = this.update(cx, |this, _| this.player.is_playing());
                match playing {
                    Ok(true) => continue,
                    Ok(false) => {
                        let _ = this.update(cx, |this, cx| {
                            let key = this.speaking.take();
                            if let Some(key) = key {
                                this.remeasure_key(key, cx);
                            }
                            this.feed(TurnInput::PlaybackEnded, cx);
                        });
                        break;
                    }
                    Err(_) => break,
                }
            }
        }));
    }

    pub(super) fn stop_playback(&mut self, cx: &mut Context<Self>) {
        self.player.stop();
        self._playback = None;
        // An unfinished clip can't be replayed later.
        self.clips.retain(|_, clip| {
            if !clip.is_complete() {
                clip.cancel();
            }
            clip.is_complete()
        });
        if let Some(key) = self.speaking.take() {
            self.remeasure_key(key, cx);
        }
    }

    pub(super) fn replay(&mut self, key: u64, pace: Pace, cx: &mut Context<Self>) {
        self.replay = Some((key, pace));
        self.feed(TurnInput::Replay, cx);
        self.replay = None;
    }
}
