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
