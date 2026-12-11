//! Where a voice chat is in its turn, as a plain state machine: the view feeds it
//! inputs (keys, recognizer results, engine events) and performs the effects it
//! returns. No GPUI and no audio, so every transition is unit tested.
//!
//! ```text
//! Idle ─Talk─▶ Recording ─Release─▶ Transcribing ─Heard─▶ Review ─Send─▶ Waiting ─Reply─▶ Speaking ─Ended─▶ Idle
//! ```
//!
//! Talk in Review re-records; Talk in Waiting or Speaking barges in.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
    /// The transcript waits for the learner to send, edit, re-record or discard it.
    Review,
    /// Sent; the Partner is replying.
    Waiting,
    Speaking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// Space pressed, or the mic button clicked when not recording.
    Talk,
    /// Space released, or the mic button clicked while recording.
    Release,
    Escape,
    /// Enter or the Send button in Review.
    Send,
    /// The recognizer's result for the last recording.
    Heard {
        empty: bool,
    },
    /// The recording ended without a result, e.g. the microphone failed.
    RecordingFailed,
    /// The Partner's reply is complete; `empty` when it was stopped before saying anything.
    ReplyDone {
        empty: bool,
    },
    ReplyFailed,
    /// Replay a Partner turn.
    Replay,
    PlaybackEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    StartRecording,
    StopRecording,
    CancelRecording,
    /// Throw the transcript under review away.
    Discard,
    /// Tell the learner nothing was heard.
    NothingHeard,
    /// Send the transcript to the engine.
    Send,
    /// Stop the Partner's reply mid-way.
    Interrupt,
    /// Speak the reply that just completed.
    SpeakReply,
    /// Speak the turn the learner asked to replay.
    SpeakReplay,
    StopPlayback,
}

impl Phase {
    /// The next phase and what to do to get there. Inputs that don't apply leave the phase unchanged.
    pub fn on(self, input: Input) -> (Phase, Vec<Effect>) {
        use Effect::*;
        use Phase::*;
        match (self, input) {
            (Idle, Input::Talk) => (Recording, vec![StartRecording]),
            (Review, Input::Talk) => (Recording, vec![Discard, StartRecording]),
            (Waiting, Input::Talk) => (Recording, vec![Interrupt, StartRecording]),
            (Speaking, Input::Talk) => (Recording, vec![StopPlayback, StartRecording]),

            (Recording, Input::Release) => (Transcribing, vec![StopRecording]),
            (Recording | Transcribing, Input::Escape) => (Idle, vec![CancelRecording]),
            (Recording | Transcribing, Input::RecordingFailed) => (Idle, vec![]),

            (Transcribing, Input::Heard { empty: true }) => (Idle, vec![NothingHeard]),
            (Transcribing, Input::Heard { empty: false }) => (Review, vec![]),

            (Review, Input::Send) => (Waiting, vec![Send]),
            (Review, Input::Escape) => (Idle, vec![Discard]),

            (Waiting, Input::ReplyDone { empty: false }) => (Speaking, vec![SpeakReply]),
            (Waiting, Input::ReplyDone { empty: true } | Input::ReplyFailed) => (Idle, vec![]),
            (Waiting, Input::Escape) => (Idle, vec![Interrupt]),

            (Idle | Speaking, Input::Replay) => (Speaking, vec![StopPlayback, SpeakReplay]),
            (Speaking, Input::PlaybackEnded) => (Idle, vec![]),
            (Speaking, Input::Escape) => (Idle, vec![StopPlayback]),

            (phase, _) => (phase, vec![]),
        }
    }

    /// Whether Space starts (or restarts) a recording in this phase.
    pub fn can_talk(self) -> bool {
        !matches!(self, Phase::Recording | Phase::Transcribing)
    }
}

#[cfg(test)]
#[path = "turn_tests.rs"]
mod tests;
