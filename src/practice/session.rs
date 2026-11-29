//! A practice session: an ordered queue of item keys drawn from one drill.

use std::collections::{HashMap, VecDeque};

use super::Drill;
use crate::store::{self, Store};

pub const DEFAULT_SIZE: usize = 20;

/// Wrong answers come back after this many other items (or at the end, if fewer remain).
const RETRY_GAP: usize = 3;

pub struct Session {
    drill: Drill,
    queue: VecDeque<String>,
    pub answered: u32,
    pub correct: u32,
}

impl Session {
    /// Picks up to `size` items from `keys`: due items first (most overdue
    /// first), then never-seen items in random order, then the weakest of the rest.
    pub fn new(drill: Drill, keys: impl IntoIterator<Item = String>, store: &Store, size: usize) -> store::Result<Self> {
        let states: HashMap<String, store::ItemState> = store.item_states(drill)?.into_iter().collect();
        let now = store::now();

        let (mut due, mut unseen, mut rest) = (Vec::new(), Vec::new(), Vec::new());
        for key in keys {
            match states.get(&key) {
                Some(state) if state.due_at <= now => due.push((state.due_at, key)),
                Some(state) => rest.push((state.leitner_box, state.due_at, key)),
                None => unseen.push(key),
            }
        }
        due.sort();
        fastrand::shuffle(&mut unseen);
        rest.sort();

        let queue = due
            .into_iter()
            .map(|(_, key)| key)
            .chain(unseen)
            .chain(rest.into_iter().map(|(_, _, key)| key))
            .take(size)
            .collect();
        Ok(Self { drill, queue, answered: 0, correct: 0 })
    }

    pub fn drill(&self) -> Drill {
        self.drill
    }

    /// Key of the item to show, or `None` once the session is over.
    pub fn current(&self) -> Option<&str> {
        self.queue.front().map(String::as_str)
    }

    pub fn remaining(&self) -> usize {
        self.queue.len()
    }

    /// Records the final outcome of the current item and moves on.
    ///
    /// Call this once the learner has seen the feedback, so an "I was right"
    /// override can flip `correct` first. Wrong items are re-queued in this session.
    pub fn finish_current(&mut self, store: &mut Store, correct: bool, answer: &str) -> store::Result<()> {
        let Some(key) = self.queue.pop_front() else { return Ok(()) };
        store.record(self.drill, &key, correct, answer)?;
        self.answered += 1;
        if correct {
            self.correct += 1;
        } else {
            self.queue.insert(RETRY_GAP.min(self.queue.len()), key);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_first_and_retry_wrong() {
        let mut store = Store::open_in_memory().unwrap();
        let d = Drill::Articles;
        store.record(d, "b", false, "x").unwrap(); // box 1 → due now
        store.record(d, "c", true, "x").unwrap(); // box 2 → due tomorrow

        let keys = ["a", "b", "c"].map(String::from);
        let mut session = Session::new(d, keys, &store, 10).unwrap();
        assert_eq!(session.current(), Some("b"));
        assert_eq!(session.remaining(), 3);

        session.finish_current(&mut store, false, "x").unwrap();
        assert_eq!(session.remaining(), 3); // re-queued
        session.finish_current(&mut store, true, "x").unwrap(); // a
        session.finish_current(&mut store, true, "x").unwrap(); // c
        assert_eq!(session.current(), Some("b"));
        assert_eq!((session.answered, session.correct), (3, 2));
    }
}
