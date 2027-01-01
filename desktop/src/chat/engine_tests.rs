use super::*;
use std::time::Duration;

/// Replies with the request's last turn, and records the order.
struct Echo(Arc<Mutex<Vec<String>>>);

impl Llm for Echo {
    fn generate(&mut self, request: &Request, on_piece: &mut dyn FnMut(&str) -> bool) -> Result<String, ChatError> {
        let text = request.turns.last().map(|(_, text)| text.clone()).unwrap_or_default();
        self.0.lock().unwrap().push(text.clone());
        on_piece(&text);
        Ok(text)
    }
}

fn echo() -> (Loader, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    (
        Box::new(move |serve| {
            serve(&mut Echo(log));
            Ok(())
        }),
        seen,
    )
}

/// Sends its result on a channel.
struct Probe {
    role: Role,
    text: &'static str,
    go: bool,
    done: Sender<Result<String, ChatError>>,
}

impl Job for Probe {
    fn role(&self) -> Role {
        self.role
    }

    fn request(&mut self) -> Option<Request> {
        Some(Request { role: self.role, turns: vec![(Author::User, self.text.into())], schema: None, max_tokens: 10 })
    }

    fn keep_going(&self) -> bool {
        self.go
    }

    fn piece(&mut self, _: &str) {}

    fn finish(self: Box<Self>, result: Result<String, ChatError>) {
        let _ = self.done.send(result);
    }
}

fn probe(text: &'static str, go: bool) -> (Box<dyn Job>, Receiver<Result<String, ChatError>>) {
    probe_as(Role::Partner, text, go)
}

fn probe_as(role: Role, text: &'static str, go: bool) -> (Box<dyn Job>, Receiver<Result<String, ChatError>>) {
    let (done, results) = mpsc::channel();
    (Box::new(Probe { role, text, go, done }), results)
}

fn result(results: &Receiver<Result<String, ChatError>>) -> Result<String, ChatError> {
    results.recv_timeout(Duration::from_secs(5)).expect("no result")
}

#[test]
fn jobs_run_in_the_order_they_came() {
    let (loader, seen) = echo();
    let engine = Engine::start(vec![loader]);
    let (first, first_done) = probe("eins", true);
    let (second, second_done) = probe("zwei", true);
    engine.submit(first);
    engine.submit(second);
    assert_eq!(result(&first_done), Ok("eins".into()));
    assert_eq!(result(&second_done), Ok("zwei".into()));
    assert_eq!(*seen.lock().unwrap(), ["eins", "zwei"]);
    assert!(engine.is_loaded());
}

#[test]
fn a_job_stopped_before_its_turn_ends_empty() {
    let (loader, seen) = echo();
    let engine = Engine::start(vec![loader]);
    let (job, done) = probe("eins", false);
    engine.submit(job);
    assert_eq!(result(&done), Ok(String::new()));
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_failed_load_fails_every_job() {
    let engine = Engine::start(vec![Box::new(|_| Err("out of memory".into()))]);
    let (job, done) = probe("eins", true);
    engine.submit(job);
    assert_eq!(result(&done), Err(ChatError::LoadFailed("out of memory".into())));
    assert!(!engine.is_loaded());
}

#[test]
fn the_engine_is_shared_while_held_and_stops_when_dropped() {
    let backend = Backend::Local("/nonexistent/shared-test.gguf".into());
    let first = Engine::shared(&backend, || vec![echo().0]);
    let second = Engine::shared(&backend, || panic!("loaded twice"));
    assert!(Arc::ptr_eq(&first, &second));

    let (job, done) = probe("eins", true);
    first.submit(job);
    assert!(result(&done).is_ok());
    drop((first, second));
    // With the last handle gone, the next conversation loads the model again.
    let mut loaded = false;
    let _third = Engine::shared(&backend, || {
        loaded = true;
        vec![echo().0]
    });
    assert!(loaded);
}

/// Waits on its gate before each reply.
struct Gated(Arc<Mutex<Receiver<()>>>);

impl Llm for Gated {
    fn generate(&mut self, request: &Request, _: &mut dyn FnMut(&str) -> bool) -> Result<String, ChatError> {
        self.0.lock().unwrap().recv().map_err(|_| ChatError::Stopped)?;
        Ok(request.turns[0].1.clone())
    }
}

#[test]
fn with_a_lane_per_role_the_tutor_does_not_wait_for_the_partner() {
    let (open, gate) = mpsc::channel();
    let gate = Arc::new(Mutex::new(gate));
    let partner: Loader = Box::new(move |serve| {
        serve(&mut Gated(gate));
        Ok(())
    });
    let engine = Engine::start(vec![partner, echo().0]);
    let (reply, reply_done) = probe_as(Role::Partner, "Hallo!", true);
    let (check, check_done) = probe_as(Role::Tutor, "geprüft", true);
    engine.submit(reply);
    engine.submit(check);
    // The Partner is stuck, and the Tutor answers anyway.
    assert_eq!(result(&check_done), Ok("geprüft".into()));
    open.send(()).unwrap();
    assert_eq!(result(&reply_done), Ok("Hallo!".into()));
    assert!(engine.is_loaded());
}
