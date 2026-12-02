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
mod tests {
    use super::Effect::*;
    use super::Phase::*;
    use super::*;

    /// Runs `inputs` from `phase` and returns the final phase and every effect, in order.
    fn run(phase: Phase, inputs: &[Input]) -> (Phase, Vec<Effect>) {
        inputs.iter().fold((phase, Vec::new()), |(phase, mut effects), input| {
            let (next, more) = phase.on(*input);
            effects.extend(more);
            (next, effects)
        })
    }

    #[test]
    fn a_full_turn() {
        let inputs = [
            Input::Talk,
            Input::Release,
            Input::Heard { empty: false },
            Input::Send,
            Input::ReplyDone { empty: false },
            Input::PlaybackEnded,
        ];
        assert_eq!(run(Idle, &inputs), (Idle, vec![StartRecording, StopRecording, Send, SpeakReply]));
    }

    #[test]
    fn escape_cancels_or_discards() {
        assert_eq!(run(Idle, &[Input::Talk, Input::Escape]), (Idle, vec![StartRecording, CancelRecording]));
        assert_eq!(Transcribing.on(Input::Escape), (Idle, vec![CancelRecording]));
        assert_eq!(Review.on(Input::Escape), (Idle, vec![Discard]));
        assert_eq!(Waiting.on(Input::Escape), (Idle, vec![Interrupt]));
        assert_eq!(Speaking.on(Input::Escape), (Idle, vec![StopPlayback]));
        assert_eq!(Idle.on(Input::Escape), (Idle, vec![]));
    }

    #[test]
    fn nothing_heard_goes_back_to_idle() {
        assert_eq!(Transcribing.on(Input::Heard { empty: true }), (Idle, vec![NothingHeard]));
        assert_eq!(Recording.on(Input::RecordingFailed), (Idle, vec![]));
    }

    #[test]
    fn talking_in_review_re_records() {
        assert_eq!(Review.on(Input::Talk), (Recording, vec![Discard, StartRecording]));
    }

    #[test]
    fn talking_over_the_partner_barges_in() {
        assert_eq!(Waiting.on(Input::Talk), (Recording, vec![Interrupt, StartRecording]));
        assert_eq!(Speaking.on(Input::Talk), (Recording, vec![StopPlayback, StartRecording]));
        // The interrupted reply still reports ReplyDone; it must not be spoken over the new recording.
        assert_eq!(Recording.on(Input::ReplyDone { empty: false }), (Recording, vec![]));
    }

    #[test]
    fn replies_that_fail_or_are_empty_are_not_spoken() {
        assert_eq!(Waiting.on(Input::ReplyDone { empty: true }), (Idle, vec![]));
        assert_eq!(Waiting.on(Input::ReplyFailed), (Idle, vec![]));
    }

    #[test]
    fn replay_only_when_nothing_else_is_going_on() {
        assert_eq!(Idle.on(Input::Replay), (Speaking, vec![StopPlayback, SpeakReplay]));
        assert_eq!(Speaking.on(Input::Replay), (Speaking, vec![StopPlayback, SpeakReplay]));
        for phase in [Recording, Transcribing, Review, Waiting] {
            assert_eq!(phase.on(Input::Replay), (phase, vec![]));
        }
    }

    #[test]
    fn keys_that_do_not_apply_change_nothing() {
        assert_eq!(Idle.on(Input::Release), (Idle, vec![]));
        assert_eq!(Idle.on(Input::Send), (Idle, vec![]));
        assert_eq!(Recording.on(Input::Talk), (Recording, vec![]));
        assert_eq!(Review.on(Input::PlaybackEnded), (Review, vec![]));
        assert!(!Recording.can_talk() && !Transcribing.can_talk() && Review.can_talk());
    }
}
