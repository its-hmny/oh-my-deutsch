//! Text-to-speech with a German Piper voice through sherpa-onnx.
//!
//! sherpa-onnx 2 no longer phonemizes text itself, so `piper-phonemize` turns
//! the German text into espeak-ng phonemes first, one list per sentence. Each
//! sentence is synthesised and appended to a [`Clip`] as soon as it's ready,
//! so playback can start before the whole reply is done.

use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig, OfflineTtsVitsModelConfig};

use super::models::Model;
use super::player::Clip;
use super::timing;

/// espeak-ng keeps global state, so phonemize one text at a time.
static PHONEMIZER: Mutex<()> = Mutex::new(());

/// How fast the voice speaks, as a share of its normal pace.
///
/// Piper's speed setting has a weaker effect than its name says (0.8 makes speech
/// only about 12 % longer), so each pace maps to a measured engine value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub label: &'static str,
    engine: f32,
}

impl Pace {
    /// Measured on the round-trip sentences with Thorsten and Kerstin (2026-12-01).
    pub const ALL: [Pace; 5] = [
        Pace { label: "0.7×", engine: 0.5 },
        Pace { label: "0.8×", engine: 0.65 },
        Pace { label: "0.9×", engine: 0.8 },
        Pace { label: "1.0×", engine: 1.0 },
        Pace { label: "1.1×", engine: 1.3 },
    ];
    pub const NORMAL: Pace = Self::ALL[3];
    pub const SLOWEST: Pace = Self::ALL[0];

    /// The value for Piper's speed setting.
    pub fn engine_speed(self) -> f32 {
        self.engine
    }

    /// Two steps slower, for "Slower".
    pub fn slower(self) -> Pace {
        let ix = Self::ALL.iter().position(|pace| *pace == self).unwrap_or(3);
        Self::ALL[ix.saturating_sub(2)]
    }
}

/// Silence between two sentences, in seconds.
const SENTENCE_GAP: f32 = 0.25;

/// A loaded voice. Loading takes about 0.3 s; one sentence about 0.5 s.
pub struct Synthesizer {
    tts: OfflineTts,
    sample_rate: u32,
}

impl Synthesizer {
    /// Loads `voice`, installed under `root`. Blocking.
    pub fn load(voice: &Model, root: &Path) -> Result<Self, String> {
        if !voice.is_installed(root) {
            return Err(format!("the voice {} isn't installed", voice.title));
        }
        let model = voice.files.iter().find(|name| name.ends_with(".onnx")).ok_or("the voice has no model file")?;
        let config = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                vits: OfflineTtsVitsModelConfig {
                    model: Some(voice.file(root, model).to_string_lossy().into_owned()),
                    tokens: Some(voice.file(root, "tokens.txt").to_string_lossy().into_owned()),
                    ..Default::default()
                },
                num_threads: 4,
                ..Default::default()
            },
            ..Default::default()
        };
        let tts = OfflineTts::create(&config).ok_or("couldn't load the voice")?;
        let sample_rate = tts.sample_rate() as u32;
        Ok(Self { tts, sample_rate })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Speaks `text` into `clip`, one sentence at a time, then marks it complete.
    /// `speed` is Piper's own setting; see [`Pace`]. Stops early when the clip is cancelled.
    pub fn speak(&self, text: &str, speed: f32, clip: &Clip) {
        let start = Instant::now();
        for sentence in self.phonemes(&speakable(text)) {
            if clip.is_cancelled() {
                break;
            }
            let config = GenerationConfig { speed, phoneme_codepoints: Some(vec![sentence]), ..Default::default() };
            if let Some(audio) = self.tts.generate_with_config("", &config, None::<fn(&[f32], f32) -> bool>) {
                if !clip.is_empty() {
                    clip.push(&vec![0.0; (SENTENCE_GAP * self.sample_rate as f32) as usize]);
                }
                clip.push(audio.samples());
            }
        }
        clip.finish();
        timing::log("tts", start, clip.len() as f32 / self.sample_rate as f32);
    }

    /// The phonemes of each sentence of `text`, as Unicode code points.
    fn phonemes(&self, text: &str) -> Vec<Vec<i32>> {
        let _lock = PHONEMIZER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(result) = piper_phonemize::phonemize(text, "de") else { return Vec::new() };
        (0..result.num_sentences())
            .filter_map(|ix| result.get_phonemes(ix))
            .filter(|phonemes| !phonemes.is_empty())
            .collect()
    }
}

/// Abbreviations read out in full. The longer forms come first.
const ABBREVIATIONS: &[(&str, &str)] = &[
    ("z. B.", "zum Beispiel"),
    ("z.B.", "zum Beispiel"),
    ("d. h.", "das heißt"),
    ("d.h.", "das heißt"),
    ("u. a.", "unter anderem"),
    ("bzw.", "beziehungsweise"),
    ("usw.", "und so weiter"),
    ("ca.", "circa"),
    ("Nr.", "Nummer"),
    ("Dr.", "Doktor"),
];

/// `text` without what a voice can't or shouldn't read: markdown marks, emoji and
/// abbreviations. The Partner is told to avoid them; this is the safety net.
pub fn speakable(text: &str) -> String {
    let mut text = text.replace('…', ", ");
    for (short, long) in ABBREVIATIONS {
        text = text.replace(short, long);
    }
    let text: String = text
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`' | '~'))
        .map(|c| if matches!(c, '#' | '>' | '|') || is_emoji(c) { ' ' } else { c })
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0xFE0F | 0x200D)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markdown_and_emoji() {
        assert_eq!(speakable("**Super!** 😀 Das ist _toll_."), "Super! Das ist toll.");
        assert_eq!(speakable("# Titel\n- Punkt"), "Titel - Punkt");
    }

    #[test]
    fn reads_abbreviations_in_full() {
        assert_eq!(speakable("Obst, z. B. Äpfel, usw."), "Obst, zum Beispiel Äpfel, und so weiter");
        assert_eq!(speakable("Das kostet ca. 5 Euro."), "Das kostet circa 5 Euro.");
        assert_eq!(speakable("Na ja… vielleicht"), "Na ja, vielleicht");
    }

    #[test]
    fn slower_is_two_steps_down() {
        assert_eq!(Pace::NORMAL.slower().label, "0.8×");
        assert_eq!(Pace::SLOWEST.slower(), Pace::SLOWEST);
    }

    #[test]
    fn leaves_plain_german_alone() {
        let text = "Möchten Sie auch ein Stück Kuchen? Gern, mit Sahne.";
        assert_eq!(speakable(text), text);
    }
}
