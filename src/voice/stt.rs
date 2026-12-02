//! Speech-to-text with Parakeet TDT v3 through sherpa-onnx, behind GPUI Kit's
//! [`SpeechRecognizer`] so that a `SpeechState` can drive it.
//!
//! The whole recording is transcribed once the learner lets go of Space; nothing
//! streams.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::App;
use gpui_kit::component::speech::{RecognitionSession, SpeechError, SpeechRecognizer, SpeechSink};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

use super::models::RECOGNIZER;
use super::timing;

/// 16 kHz mono, what `Microphone` delivers and Parakeet expects.
pub const SAMPLE_RATE: u32 = 16_000;

/// Recordings shorter than this count as "nothing said".
const MIN_SAMPLES: usize = SAMPLE_RATE as usize * 3 / 10;

/// A loaded Parakeet model. Loading takes about a second; transcribing a short
/// sentence about 0.2 s.
pub struct Transcriber {
    recognizer: OfflineRecognizer,
}

impl Transcriber {
    /// Loads the model installed under `root`. Blocking.
    pub fn load(root: &Path) -> Result<Self, String> {
        if !RECOGNIZER.is_installed(root) {
            return Err("the speech recognition model isn't installed".into());
        }
        let file = |name: &str| Some(RECOGNIZER.file(root, name).to_string_lossy().into_owned());
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer = OfflineTransducerModelConfig {
            encoder: file("encoder.int8.onnx"),
            decoder: file("decoder.int8.onnx"),
            joiner: file("joiner.int8.onnx"),
        };
        config.model_config.tokens = file("tokens.txt");
        config.model_config.model_type = Some("nemo_transducer".into());
        config.model_config.num_threads = 4;
        let recognizer = OfflineRecognizer::create(&config).ok_or("couldn't load the speech recognition model")?;
        Ok(Self { recognizer })
    }

    /// The text spoken in `samples` (mono, at `sample_rate`), trimmed.
    pub fn transcribe(&self, samples: &[f32], sample_rate: u32) -> String {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(sample_rate as i32, samples);
        self.recognizer.decode(&stream);
        stream.get_result().map(|result| result.text.trim().to_string()).unwrap_or_default()
    }
}

/// The transcriber a [`ParakeetRecognizer`] uses, filled in once it has loaded.
pub type SharedTranscriber = Rc<RefCell<Option<Arc<Transcriber>>>>;

/// Records the whole utterance, then transcribes it on a background thread.
pub struct ParakeetRecognizer {
    transcriber: SharedTranscriber,
}

impl ParakeetRecognizer {
    pub fn new(transcriber: SharedTranscriber) -> Self {
        Self { transcriber }
    }
}

impl SpeechRecognizer for ParakeetRecognizer {
    fn is_available(&self, _: &App) -> bool {
        self.transcriber.borrow().is_some()
    }

    fn start(&self, sink: SpeechSink, cx: &mut App) -> Result<Box<dyn RecognitionSession>, SpeechError> {
        let transcriber = self.transcriber.borrow().clone().ok_or(SpeechError::Unsupported)?;
        sink.ready(cx);
        Ok(Box::new(Recording { transcriber, sink, samples: Vec::new() }))
    }
}

struct Recording {
    transcriber: Arc<Transcriber>,
    sink: SpeechSink,
    samples: Vec<i16>,
}

impl RecognitionSession for Recording {
    fn push_audio(&mut self, samples: &[i16], _: &mut App) {
        self.samples.extend_from_slice(samples);
    }

    fn finish(&mut self, cx: &mut App) {
        let samples = std::mem::take(&mut self.samples);
        let sink = self.sink.clone();
        if samples.len() < MIN_SAMPLES {
            sink.finish(cx);
            return;
        }
        let transcriber = self.transcriber.clone();
        let task = cx.background_executor().spawn(async move {
            let start = Instant::now();
            let audio: Vec<f32> = samples.iter().map(|&sample| sample as f32 / 32768.0).collect();
            let text = transcriber.transcribe(&audio, SAMPLE_RATE);
            timing::log("stt", start, audio.len() as f32 / SAMPLE_RATE as f32);
            text
        });
        // The sink ignores results once the session is cancelled, so the task may outlive it.
        cx.spawn(async move |cx| {
            let text = task.await;
            cx.update(|cx| {
                if !text.is_empty() {
                    sink.phrase(text, cx);
                }
                sink.finish(cx);
            });
        })
        .detach();
    }
}

/// Plays fixed 16 kHz mono samples instead of the microphone, then silence, for
/// `examples/screenshots.rs` and local test harnesses. Set it as a global before
/// a voice chat opens.
#[cfg(feature = "screenshots")]
#[derive(Clone)]
pub struct TestInput(pub Rc<Vec<i16>>);

#[cfg(feature = "screenshots")]
impl gpui_kit::Global for TestInput {}

#[cfg(feature = "screenshots")]
impl gpui_kit::component::speech::AudioInput for TestInput {
    fn start(
        &self,
        _: gpui_kit::component::speech::AudioFormat,
        sink: gpui_kit::component::speech::AudioSink,
        cx: &mut App,
    ) -> Result<gpui_kit::Subscription, SpeechError> {
        const CHUNK: usize = SAMPLE_RATE as usize * 80 / 1000;
        let samples = self.0.clone();
        let task = cx.spawn(async move |cx| {
            let silence = vec![0; CHUNK];
            let chunks = samples.chunks(CHUNK).map(<[i16]>::to_vec).collect::<Vec<_>>();
            for chunk in chunks.into_iter().chain(std::iter::repeat(silence)) {
                cx.background_executor().timer(std::time::Duration::from_millis(80)).await;
                cx.update(|cx| sink.push(chunk, cx));
            }
        });
        Ok(gpui_kit::Subscription::new(move || drop(task)))
    }
}
