//! Voice: speech in and speech out for the voice chat, all local.
//!
//! - [`mic`]: what to tell the learner when recording fails, per system;
//! - [`models`]: the downloadable models and where they live;
//! - [`stt`]: Parakeet speech-to-text behind GPUI Kit's `SpeechRecognizer`;
//! - [`tts`]: Piper text-to-speech, sentence by sentence;
//! - [`player`]: playback through the default output device;
//! - [`turn`]: the state machine of one voice turn.
//!
//! No views and no SQL; `ui::voice` wires these to the chat engine. See
//! `docs/design/voice.md`.

pub mod mic;
pub mod models;
pub mod player;
pub mod stt;
pub mod tts;
pub mod turn;

/// Stage timings on stderr when `OMD_VOICE_TIMING` is set.
pub mod timing {
    use std::time::Instant;

    pub fn enabled() -> bool {
        std::env::var_os("OMD_VOICE_TIMING").is_some()
    }

    /// Logs how long `stage` took for `audio_seconds` of audio.
    pub fn log(stage: &str, start: Instant, audio_seconds: f32) {
        if enabled() {
            eprintln!(
                "[voice] {stage}: {:.0} ms for {audio_seconds:.1} s of audio",
                start.elapsed().as_secs_f32() * 1000.0
            );
        }
    }

    /// Logs how long `stage` took.
    pub fn log_span(stage: &str, start: Instant) {
        if enabled() {
            eprintln!("[voice] {stage}: {:.0} ms", start.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

/// German sentences for the round-trip test and the bench: umlauts, ß, numbers,
/// separable verbs, the Perfekt, and a few learner mistakes.
pub const ROUND_TRIP: &[&str] = &[
    "Guten Tag! Was darf ich Ihnen bringen?",
    "Ich möchte einen Kaffee und ein Stück Apfelkuchen, bitte.",
    "Am Wochenende bin ich mit meiner Schwester nach Hamburg gefahren.",
    "Er hat ihm das Buch gegeben, weil er es lesen wollte.",
    "Wie spät ist es? Es ist halb drei.",
    "Ich stehe jeden Morgen um sieben Uhr auf.",
    "Kannst du mir bitte die Straße zeigen?",
    "Meine Großmutter wohnt in einem kleinen Dorf in Bayern.",
    "Wir haben gestern Abend einen Film gesehen.",
    "Das Wetter ist heute schöner als gestern.",
    "Ich interessiere mich für Musik und Fußball.",
    "Wo ist der nächste Bahnhof?",
    "Sie hat den Brief schon geschrieben.",
    "Ich habe drei Brüder und eine Schwester.",
    "Nächste Woche fahren wir in den Urlaub.",
    "Könnten Sie das bitte noch einmal wiederholen?",
    "Der Zug kommt um zwanzig nach acht an.",
    "Ich habe nach Berlin gefahren.",
    "Gestern ich bin ins Kino gegangen.",
    "Ich gebe der Mann das Buch.",
];

#[cfg(test)]
mod tests;
