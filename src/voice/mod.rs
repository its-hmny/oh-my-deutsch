//! Voice: speech in and speech out for the voice chat, all local.
//!
//! - [`models`]: the downloadable models and where they live;
//! - [`stt`]: Parakeet speech-to-text behind GPUI Kit's `SpeechRecognizer`;
//! - [`tts`]: Piper text-to-speech, sentence by sentence;
//! - [`player`]: playback through the default output device;
//! - [`turn`]: the state machine of one voice turn.
//!
//! No views and no SQL; `ui::voice` wires these to the chat engine. See
//! `docs/design/voice.md`.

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
mod tests {
    use super::models::{self, RECOGNIZER, VOICES};
    use super::player::Clip;
    use super::stt::Transcriber;
    use super::tts::Synthesizer;
    use super::*;

    /// Words, lowercased, without punctuation.
    fn words(text: &str) -> Vec<String> {
        text.split_whitespace()
            .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
            .filter(|word| !word.is_empty())
            .collect()
    }

    /// Word edit distance between two texts.
    fn word_errors(said: &str, heard: &str) -> usize {
        let (a, b) = (words(said), words(heard));
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, wa) in a.iter().enumerate() {
            let mut prev = row[0];
            row[0] = i + 1;
            for (j, wb) in b.iter().enumerate() {
                let cur = row[j + 1];
                row[j + 1] = (prev + usize::from(wa != wb)).min(row[j] + 1).min(cur + 1);
                prev = cur;
            }
        }
        row[b.len()]
    }

    #[test]
    fn word_errors_counts_edits() {
        assert_eq!(word_errors("Ich habe nach Berlin gefahren.", "ich habe nach berlin gefahren"), 0);
        assert_eq!(word_errors("einen Kaffee bitte", "ein Kaffee bitte"), 1);
        assert_eq!(word_errors("eins zwei", "eins zwei drei"), 1);
    }

    /// Piper speaks every round-trip sentence and Parakeet transcribes it. Needs the
    /// installed models: run with `cargo test --release -- --ignored`.
    #[test]
    #[ignore]
    fn round_trip_through_tts_and_stt() {
        let root = models::default_root();
        if !RECOGNIZER.is_installed(&root) || !VOICES[0].is_installed(&root) {
            eprintln!("Skipped: install the Voice models first (open Voice in the app).");
            return;
        }
        let stt = Transcriber::load(&root).unwrap();
        let tts = Synthesizer::load(&VOICES[0], &root).unwrap();

        let (mut errors, mut total) = (0, 0);
        for said in ROUND_TRIP {
            let clip = Clip::new(tts.sample_rate());
            tts.speak(said, 1.0, &clip);
            let heard = stt.transcribe(&clip.samples(), clip.sample_rate());
            let wrong = word_errors(said, &heard);
            if wrong > 0 {
                eprintln!("said:  {said}\nheard: {heard}");
            }
            errors += wrong;
            total += words(said).len();
        }
        let rate = errors as f32 / total as f32;
        eprintln!("word error rate: {:.1} % ({errors} of {total} words)", rate * 100.0);
        assert!(rate < 0.08, "word error rate {rate:.3} is too high");
    }

    /// Slower speech is longer and still understood.
    #[test]
    #[ignore]
    fn speed_changes_the_length() {
        let root = models::default_root();
        if !RECOGNIZER.is_installed(&root) || !VOICES[0].is_installed(&root) {
            eprintln!("Skipped: install the Voice models first (open Voice in the app).");
            return;
        }
        let stt = Transcriber::load(&root).unwrap();
        let tts = Synthesizer::load(&VOICES[0], &root).unwrap();
        let said = "Kannst du mir bitte die Straße zeigen?";
        let (normal, slow) = (Clip::new(tts.sample_rate()), Clip::new(tts.sample_rate()));
        tts.speak(said, 1.0, &normal);
        tts.speak(said, tts::Pace::SLOWEST.engine_speed(), &slow);
        assert!(slow.len() as f32 > normal.len() as f32 * 1.2);
        assert_eq!(word_errors(said, &stt.transcribe(&slow.samples(), slow.sample_rate())), 0);
    }
}
