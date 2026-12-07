use super::*;
use std::os::unix::fs::PermissionsExt as _;
use std::time::Duration;

/// A stand-in for `claude`: answers each stdin line with init, a delta and a
/// result. With `--resume missing` it fails like the real CLI does.
const FAKE_CLAUDE: &str = r#"#!/bin/sh
case "$*" in *"--resume missing"*)
  read line
  echo '{"type":"result","subtype":"error_during_execution","is_error":true}'
  exit 1;;
esac
case "$*" in *--json-schema*) tutor=1;; *) tutor=0;; esac
while read line; do
  echo '{"type":"system","subtype":"init","session_id":"s-1"}'
  if [ $tutor = 1 ]; then
    echo '{"type":"result","subtype":"success","is_error":false,"structured_output":{"kind":"feedback","corrected":"Hallo!","issues":[]}}'
  else
    echo '{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hal"}}}'
    echo '{"type":"result","subtype":"success","is_error":false,"result":"Hallo!"}'
  fi
done
"#;

fn fake_binary() -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("omd-chat-test-{}-{}", std::process::id(), fastrand::u32(..)));
    std::fs::create_dir_all(&dir).unwrap();
    let binary = dir.join("claude");
    std::fs::write(&binary, FAKE_CLAUDE).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    (binary, dir)
}

fn backend() -> Backend {
    let provider = provider::all()[0];
    Backend { provider, settings: provider::ProviderSettings::new(provider) }
}

fn next(receiver: &Receiver<ChatEvent>) -> ChatEvent {
    for _ in 0..500 {
        match receiver.try_recv() {
            Ok(ChatEvent::Status(_)) => continue,
            Ok(event) => return event,
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    panic!("no event");
}

fn events_for(receiver: &Receiver<ChatEvent>, count: usize) -> Vec<ChatEvent> {
    let mut events: Vec<_> = (0..count).map(|_| next(receiver)).collect();
    // The two roles run concurrently; sort for stable assertions.
    events.sort_by_key(|event| format!("{event:?}"));
    events
}

#[test]
fn a_turn_streams_the_reply_and_returns_feedback() {
    let (binary, dir) = fake_binary();
    let config = ChatConfig::new(Level::A1, Mode::Free);
    let (mut conversation, events) = Conversation::start_with(&backend(), binary, dir, &config).unwrap();
    let turn = conversation.send(None, "Halo!");

    let events = events_for(&events, 5);
    let kinds: Vec<_> = events.iter().map(|e| format!("{e:?}").split([' ', '{']).next().unwrap().to_string()).collect();
    assert_eq!(kinds, ["Feedback", "ReplyDelta", "ReplyDone", "Session", "Session"]);
    assert!(
        matches!(&events[0], ChatEvent::Feedback { turn: t, feedback } if *t == turn && feedback.corrected == "Hallo!")
    );
    assert!(matches!(&events[2], ChatEvent::ReplyDone { text, .. } if text == "Hallo!"));
}

#[test]
fn a_failed_resume_starts_a_fresh_session() {
    let (binary, dir) = fake_binary();
    let config = ChatConfig {
        sessions: SessionIds { partner: Some("missing".into()), tutor: None },
        ..ChatConfig::new(Level::A1, Mode::Free)
    };
    let (mut conversation, events) = Conversation::start_with(&backend(), binary, dir, &config).unwrap();
    conversation.open();

    let events = events_for(&events, 3);
    assert!(matches!(&events[0], ChatEvent::ReplyDelta { .. }));
    assert!(matches!(&events[1], ChatEvent::ReplyDone { text, .. } if text == "Hallo!"));
    assert!(matches!(&events[2], ChatEvent::Session { role: Role::Partner, id } if id == "s-1"));
}

#[test]
fn topic_of_the_day_is_stable_and_within_level() {
    let today = topic_of_the_day(Level::A1, 20_000).unwrap();
    assert_eq!(today.key(), topic_of_the_day(Level::A1, 20_000).unwrap().key());
    for day in 0..50 {
        let level = match topic_of_the_day(Level::A1, day).unwrap() {
            Mode::Topic(topic) => topic.level,
            Mode::RolePlay(scenario) => scenario.level,
            Mode::Free => unreachable!(),
        };
        assert_eq!(level, Level::A1);
    }
}

#[test]
fn only_role_plays_have_a_goal() {
    let scenario = content::get().scenario("cafe").unwrap();
    assert_eq!(Mode::RolePlay(scenario).goal(), Some(scenario.learner_goal.as_str()));
    assert_eq!(Mode::Free.goal(), None);
}
