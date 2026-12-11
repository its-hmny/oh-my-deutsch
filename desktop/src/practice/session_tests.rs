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

    let answer = |correct| Attempt { correct, answer: "x", ..Default::default() };
    session.finish_current(&mut store, answer(false)).unwrap();
    assert_eq!(session.remaining(), 3); // re-queued
    session.finish_current(&mut store, answer(true)).unwrap(); // a
    session.finish_current(&mut store, answer(true)).unwrap(); // c
    assert_eq!(session.current(), Some("b"));
    assert_eq!((session.answered, session.correct, session.first_try), (3, 2, 2));
    assert_eq!(session.missed(), ["b"]);

    // The retry of b is recorded as such, all in one store session.
    session.finish_current(&mut store, answer(true)).unwrap();
    let rows = store.attempts(Some(d), None).unwrap();
    let first_tries: Vec<_> = rows.iter().skip(2).map(|row| (row.item.as_str(), row.first_try)).collect();
    assert_eq!(first_tries, [("b", true), ("a", true), ("c", true), ("b", false)]);
    assert!(rows[2].session.is_some() && rows.iter().skip(2).all(|row| row.session == rows[2].session));
}

#[test]
fn put_first() {
    let store = Store::open_in_memory().unwrap();
    let mut session = Session::new(Drill::Articles, ["a", "b"].map(String::from), &store, 10).unwrap();
    session.put_first("z");
    assert_eq!((session.current(), session.remaining()), (Some("z"), 3));
    session.put_first("b");
    assert_eq!((session.current(), session.remaining()), (Some("b"), 3));
}

/// Answers each of `case["answers"]` outside any session, at its time, then pins the clock to `case["now"]`.
fn answered_store(case: &serde_json::Value) -> Store {
    let mut store = Store::open_in_memory().unwrap();
    for answer in case["answers"].as_array().unwrap() {
        let attempt = Attempt { correct: answer["correct"].as_bool().unwrap(), answer: "", ..Default::default() };
        let (item, at) = (answer["item"].as_str().unwrap(), answer["at"].as_i64().unwrap());
        store.record_attempt_at(Drill::Articles, item, &attempt, at).unwrap();
    }
    store.set_clock(case["now"].as_i64().unwrap());
    store
}

fn session_for(case: &serde_json::Value, store: &Store) -> Session {
    let keys = case["keys"].as_array().unwrap().iter().map(|key| key.as_str().unwrap().to_string());
    Session::new(Drill::Articles, keys, store, case["size"].as_u64().unwrap() as usize).unwrap()
}

/// Whether `queue` is the expected one, written as in helpers/parity/session.json.
fn queue_matches(queue: &VecDeque<String>, expected: &serde_json::Value) -> bool {
    let strings = |value: &serde_json::Value| -> Vec<String> {
        value.as_array().unwrap().iter().map(|key| key.as_str().unwrap().to_string()).collect()
    };
    let mut rest: Vec<&String> = queue.iter().collect();
    for part in expected.as_array().unwrap() {
        let (count, allowed) = match part {
            serde_json::Value::String(key) => (1, vec![key.clone()]),
            serde_json::Value::Array(keys) => (keys.len(), strings(part)),
            _ => (part["some"].as_u64().unwrap() as usize, strings(&part["of"])),
        };
        if rest.len() < count {
            return false;
        }
        let mut taken: Vec<&String> = rest.drain(..count).collect();
        taken.sort();
        taken.dedup();
        if taken.len() != count || !taken.iter().all(|key| allowed.contains(key)) {
            return false;
        }
    }
    rest.is_empty()
}

/// The cases in helpers/parity/session.json, which the mobile app's port (mobile/lib/practice/session.ts) runs too.
#[test]
fn parity_cases() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../../helpers/parity/session.json")).unwrap();
    let mut failures = Vec::new();

    for case in cases["queues"].as_array().unwrap() {
        let store = answered_store(case);
        let session = session_for(case, &store);
        if !queue_matches(&session.queue, &case["queue"]) {
            failures.push(format!("{}: got {:?}", case["name"], session.queue));
        }
    }

    for case in cases["sessions"].as_array().unwrap() {
        let name = &case["name"];
        let mut store = answered_store(case);
        let mut session = session_for(case, &store);
        for step in case["steps"].as_array().unwrap() {
            let attempt = Attempt { correct: step["correct"].as_bool().unwrap(), answer: "x", ..Default::default() };
            session.finish_current(&mut store, attempt).unwrap();
            if !queue_matches(&session.queue, &step["queue"]) {
                failures.push(format!("{name}: after {step}, got {:?}", session.queue));
            }
        }
        let counts = (u64::from(session.answered), u64::from(session.correct), u64::from(session.first_try));
        let expected =
            (case["answered"].as_u64().unwrap(), case["right"].as_u64().unwrap(), case["firstTry"].as_u64().unwrap());
        if counts != expected {
            failures.push(format!("{name}: (answered, right, first try) {counts:?}, expected {expected:?}"));
        }
        let missed: Vec<&str> = case["missed"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
        if session.missed() != missed {
            failures.push(format!("{name}: missed {:?}", session.missed()));
        }
        let attempts: Vec<(String, bool)> = store
            .attempts(Some(Drill::Articles), None)
            .unwrap()
            .into_iter()
            .filter(|row| row.session.is_some())
            .map(|row| (row.item, row.first_try))
            .collect();
        let expected: Vec<(String, bool)> = case["attempts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pair| (pair[0].as_str().unwrap().to_string(), pair[1].as_bool().unwrap()))
            .collect();
        if attempts != expected {
            failures.push(format!("{name}: attempts {attempts:?}"));
        }
    }
    assert!(failures.is_empty(), "parity cases failed:\n{}", failures.join("\n"));
}
