use super::*;

fn texts(turns: &[(Author, String)]) -> Vec<(Author, &str)> {
    turns.iter().map(|(author, text)| (*author, text.as_str())).collect()
}

#[test]
fn a_request_has_the_system_prompt_and_the_messages_up_to_its_turn() {
    let mut history = History::default();
    history.push(1, OPENING);
    history.answer(1, "Hallo! Wie heißt du?");
    history.push(2, "Ich heiße Sam.");
    history.push(3, "Und du?");
    let turns = history.request("System", 2).unwrap();
    assert_eq!(
        texts(&turns),
        [
            (Author::System, "System"),
            (Author::User, OPENING),
            (Author::Model, "Hallo! Wie heißt du?"),
            (Author::User, "Ich heiße Sam."),
        ]
    );
    assert_eq!(history.request("System", 9), None);
}

#[test]
fn a_late_reply_goes_after_its_message() {
    let mut history = History::default();
    history.push(1, "Hallo!");
    history.push(2, "Wie geht's?");
    history.answer(1, "Hallo, Sam!");
    let turns = history.request("System", 2).unwrap();
    assert_eq!(
        texts(&turns[1..]),
        [(Author::User, "Hallo!"), (Author::Model, "Hallo, Sam!"), (Author::User, "Wie geht's?")]
    );
}

#[test]
fn unanswered_messages_in_a_row_are_read_as_one() {
    let mut history = History::default();
    history.push(1, "Hallo!");
    history.push(2, "Bist du da?");
    let turns = history.request("System", 2).unwrap();
    assert_eq!(texts(&turns[1..]), [(Author::User, "Hallo!\n\nBist du da?")]);
}

#[test]
fn a_retry_takes_over_the_unanswered_message() {
    let mut history = History::default();
    history.push(1, "Hallo!");
    history.retry(2, "Hallo!", &[]);
    assert_eq!(history.request("System", 1), None);
    assert_eq!(texts(&history.request("System", 2).unwrap()[1..]), [(Author::User, "Hallo!")]);
    // Once answered, the same words again are a new message.
    history.answer(2, "Hallo!");
    history.retry(3, "Hallo!", &[]);
    assert_eq!(history.request("System", 3).unwrap().len(), 4);
}

#[test]
fn a_retry_answers_an_older_message_where_it_is() {
    let mut history = History::default();
    history.push(1, OPENING);
    history.push(2, "Hallo!");
    // The opening failed and the learner wrote since; retrying it keeps its place.
    history.retry(3, OPENING, &[2]);
    history.answer(3, "Guten Tag!");
    let turns = history.request("System", 2).unwrap();
    assert_eq!(texts(&turns[1..]), [(Author::User, OPENING), (Author::Model, "Guten Tag!"), (Author::User, "Hallo!")]);
}

#[test]
fn a_retry_leaves_a_message_still_waiting_alone() {
    let mut history = History::default();
    history.push(1, "Ja");
    history.push(2, "Ja");
    // Turn 1's reply failed; turn 2 is still waiting.
    history.retry(3, "Ja", &[2]);
    assert!(history.request("System", 2).is_some());
    assert_eq!(texts(&history.request("System", 3).unwrap()[1..]), [(Author::User, "Ja")]);
}

#[test]
fn an_empty_reply_is_not_kept() {
    let mut history = History::default();
    history.push(1, "Hallo!");
    history.answer(1, "  ");
    history.push(2, "Hallo?");
    assert_eq!(texts(&history.request("System", 2).unwrap()[1..]), [(Author::User, "Hallo!\n\nHallo?")]);
}

#[test]
fn a_reopened_chat_starts_with_the_user() {
    let mut history = History::new(&[(Speaker::Partner, "Guten Tag!".into())]);
    history.push(1, "Hallo!");
    let turns = history.request("System", 1).unwrap();
    assert_eq!(texts(&turns[1..]), [(Author::User, OPENING), (Author::Model, "Guten Tag!"), (Author::User, "Hallo!")]);
}

#[test]
fn long_messages_make_the_window_jump_sooner() {
    let long = "Wort ".repeat(MAX_CHARS / 10);
    let mut history = History::default();
    for turn in 1..=4 {
        history.push(turn, &long);
        history.answer(turn, &long);
    }
    let chars: usize = history.lines[history.start..].iter().map(|line| line.text.len()).sum();
    assert!(chars <= KEEP_CHARS + long.len(), "{chars}");
    assert!(history.start > 0);
}

#[test]
fn the_window_jumps_and_then_stays() {
    let seed: Vec<(Speaker, String)> = (0..MAX_LINES)
        .map(|i| (if i % 2 == 0 { Speaker::Learner } else { Speaker::Partner }, format!("Satz {i}")))
        .collect();
    let mut history = History::new(&seed);
    assert_eq!(history.start, 0);
    history.push(1, "Noch einer.");
    assert_eq!(history.start, MAX_LINES + 1 - KEEP_LINES);
    let first = history.request("System", 1).unwrap();
    history.answer(1, "Gut.");
    history.push(2, "Und jetzt?");
    let second = history.request("System", 2).unwrap();
    // The next request starts like the one before, so the model only reads the new part.
    assert_eq!(second[..first.len()], first[..]);
}
