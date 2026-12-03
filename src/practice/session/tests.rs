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
