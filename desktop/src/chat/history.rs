//! The Partner's conversation as the model reads it: every message so far, and
//! which of them go into the next request.
//!
//! The model keeps no sessions, so each request carries the conversation. Only
//! the newest messages fit, but the window moves in jumps rather than one
//! message at a time: between jumps every request starts like the previous one,
//! and the model only reads what's new (see [`super::llama`]).

use super::engine::Author;
use super::prompts::OPENING;
use super::{Speaker, TurnId};

/// The window jumps once it holds more messages, or more characters, than this…
const MAX_LINES: usize = 40;
const MAX_CHARS: usize = 6000;
/// …down to at most this many. About three characters of German make a token, so
/// a full window stays well within the model's context.
const KEEP_LINES: usize = 20;
const KEEP_CHARS: usize = MAX_CHARS / 2;

#[derive(Clone, Debug, PartialEq)]
struct Line {
    /// The turn a learner (or app) message asks for a reply on.
    turn: Option<TurnId>,
    author: Author,
    text: String,
}

#[derive(Debug, Default)]
pub struct History {
    lines: Vec<Line>,
    /// The first line in the window.
    start: usize,
}

impl History {
    /// A conversation so far, e.g. a saved chat being reopened.
    pub fn new(seed: &[(Speaker, String)]) -> Self {
        let lines = seed
            .iter()
            .map(|(speaker, text)| {
                let author = match speaker {
                    Speaker::Partner => Author::Model,
                    Speaker::Learner => Author::User,
                };
                Line { turn: None, author, text: text.clone() }
            })
            .collect();
        let mut this = Self { lines, start: 0 };
        this.slide();
        this
    }

    /// Adds a learner (or app) message that `turn` replies to.
    pub fn push(&mut self, turn: TurnId, text: &str) {
        self.lines.push(Line { turn: Some(turn), author: Author::User, text: text.to_string() });
        self.slide();
    }

    /// Asks again for a reply to `text`: to the newest message with those words that
    /// has no reply and isn't waiting for one (`pending`), where it is; else to a new one.
    pub fn retry(&mut self, turn: TurnId, text: &str, pending: &[TurnId]) {
        let unanswered = |at: usize| self.lines.get(at + 1).is_none_or(|next| next.author == Author::User);
        let found = (0..self.lines.len()).rev().find(|&at| {
            let line = &self.lines[at];
            line.author == Author::User
                && line.text == text
                && unanswered(at)
                && line.turn.is_none_or(|turn| !pending.contains(&turn))
        });
        match found {
            Some(at) => self.lines[at].turn = Some(turn),
            None => self.push(turn, text),
        }
    }

    /// The turns to send for the reply to `turn`: the system prompt, then the
    /// window up to the message `turn` replies to. `None` if there's no such message.
    pub fn request(&self, system: &str, turn: TurnId) -> Option<Vec<(Author, String)>> {
        let end = self.position(turn)?;
        let mut turns = vec![(Author::System, system.to_string())];
        // Chat templates want the user to speak first.
        if self.lines[self.start.min(end)].author == Author::Model {
            turns.push((Author::User, OPENING.to_string()));
        }
        for line in &self.lines[self.start.min(end)..=end] {
            match turns.last_mut() {
                // Two messages in a row from one side, e.g. after a failed reply, are read as one.
                Some((author, text)) if *author == line.author => {
                    text.push_str("\n\n");
                    text.push_str(&line.text);
                }
                _ => turns.push((line.author, line.text.clone())),
            }
        }
        Some(turns)
    }

    /// Adds the reply to `turn` right after the message it answers, so replies stay
    /// in order when the learner wrote again before it came.
    pub fn answer(&mut self, turn: TurnId, text: &str) {
        let (Some(at), false) = (self.position(turn), text.trim().is_empty()) else { return };
        self.lines.insert(at + 1, Line { turn: None, author: Author::Model, text: text.trim().to_string() });
        self.slide();
    }

    fn position(&self, turn: TurnId) -> Option<usize> {
        self.lines.iter().rposition(|line| line.turn == Some(turn))
    }

    fn slide(&mut self) {
        let chars = |lines: &[Line]| lines.iter().map(|line| line.text.chars().count()).sum::<usize>();
        let window = &self.lines[self.start..];
        if window.len() <= MAX_LINES && chars(window) <= MAX_CHARS {
            return;
        }
        // Jump to the newest messages that fit, keeping at least the last one.
        let mut start = self.lines.len().saturating_sub(KEEP_LINES);
        while start + 1 < self.lines.len() && chars(&self.lines[start..]) > KEEP_CHARS {
            start += 1;
        }
        self.start = start;
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
