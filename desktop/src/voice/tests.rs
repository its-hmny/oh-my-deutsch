use super::player::Clip;
use super::stt::Transcriber;
use super::tts::Synthesizer;
use super::*;
use crate::models::{self, RECOGNIZER, VOICES};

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
