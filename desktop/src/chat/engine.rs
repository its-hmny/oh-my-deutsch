//! The chat model's thread. It loads the model once, then answers [`Job`]s one
//! at a time, in the order they came, for every open conversation. The model
//! itself is behind [`Llm`], so the tests can run the engine on a fake one.
//!
//! The model stays loaded while a conversation holds the [`Engine`]; the last
//! one to close unloads it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::thread::JoinHandle;

use super::{ChatError, Role};

/// Who wrote a turn of a [`Request`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Author {
    System,
    User,
    Model,
}

impl Author {
    /// The role name chat templates use.
    pub fn as_str(self) -> &'static str {
        match self {
            Author::System => "system",
            Author::User => "user",
            Author::Model => "assistant",
        }
    }
}

/// What to ask the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// Whose kept context to use. The model keeps what it last read for each role,
    /// so a request that starts like the role's previous one only reads the rest.
    pub role: Role,
    pub turns: Vec<(Author, String)>,
    /// A GBNF grammar the reply must follow, picked greedily; `None` for free text.
    pub grammar: Option<String>,
    pub max_tokens: usize,
}

/// A loaded model.
pub trait Llm {
    /// Writes the reply to `request`, passing each new piece of text to `on_piece`,
    /// and stops early when that returns `false`. Returns the reply so far.
    fn generate(&mut self, request: &Request, on_piece: &mut dyn FnMut(&str) -> bool) -> Result<String, String>;
}

/// Loads a model and runs the function it's given with it, until that returns.
/// Returns why the model couldn't be loaded.
pub type Loader = Box<dyn FnOnce(&mut dyn FnMut(&mut dyn Llm)) -> Result<(), String> + Send>;

/// One reply to write. Dropping a job that hasn't [`finished`](Job::finish)
/// means the engine stopped.
pub trait Job: Send {
    /// What to ask, read when the job's turn comes; `None` to skip it.
    fn request(&mut self) -> Option<Request>;
    /// Whether to go on, checked before starting and after every piece.
    fn keep_going(&self) -> bool;
    fn piece(&mut self, text: &str);
    /// What to ask next, given the reply to the last request, before anything else
    /// in the queue. The job finishes with the last reply.
    fn follow_up(&mut self, _reply: &str) -> Option<Request> {
        None
    }
    fn finish(self: Box<Self>, result: Result<String, ChatError>);
}

/// The chat model's thread, shared by the open conversations.
pub struct Engine {
    jobs: Sender<Box<dyn Job>>,
    loaded: Arc<AtomicBool>,
}

/// The engine of the model at a path, while a conversation holds it, and its thread.
static SHARED: Mutex<Option<Running>> = Mutex::new(None);

struct Running {
    path: PathBuf,
    engine: Weak<Engine>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// An engine of its own, outside [`Self::shared`], for the tests.
    #[cfg(test)]
    pub fn start(loader: Loader) -> Arc<Self> {
        Self::spawn(loader).0
    }

    /// Starts the thread, which loads the model with `loader`. The thread is `None`
    /// if it couldn't start, and then every job fails as stopped.
    fn spawn(loader: Loader) -> (Arc<Self>, Option<JoinHandle<()>>) {
        let (jobs, receiver) = mpsc::channel::<Box<dyn Job>>();
        let loaded = Arc::new(AtomicBool::new(false));
        let flag = loaded.clone();
        let thread = std::thread::Builder::new().name("chat-model".into()).spawn(move || {
            let result = loader(&mut |llm| serve(llm, &receiver, &flag));
            if let Err(reason) = result {
                // Everything sent before and after fails the same way, until the conversations close.
                for job in receiver {
                    job.finish(Err(ChatError::LoadFailed(reason.clone())));
                }
            }
        });
        (Arc::new(Self { jobs, loaded }), thread.ok())
    }

    /// The engine for the model at `path`: the one already running, or a new one
    /// that loads it with `loader`.
    pub fn shared(path: &Path, loader: impl FnOnce() -> Loader) -> Arc<Self> {
        let mut shared = SHARED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(running) = shared.as_mut() {
            if running.path == path
                && let Some(engine) = running.engine.upgrade()
            {
                return engine;
            }
            // A closed engine's thread stops within a token; wait for it to free the
            // model, so two copies are never in memory at once.
            if running.engine.strong_count() == 0
                && let Some(thread) = running.thread.take()
            {
                let _ = thread.join();
            }
        }
        let (engine, thread) = Self::spawn(loader());
        *shared = Some(Running { path: path.to_path_buf(), engine: Arc::downgrade(&engine), thread });
        engine
    }

    /// Whether the model has loaded.
    pub fn is_loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed)
    }

    /// Queues `job` after the ones already sent.
    pub fn submit(&self, job: Box<dyn Job>) {
        if let Err(mpsc::SendError(job)) = self.jobs.send(job) {
            job.finish(Err(ChatError::Stopped));
        }
    }
}

/// Answers jobs until every [`Engine`] handle is gone.
fn serve(llm: &mut dyn Llm, jobs: &Receiver<Box<dyn Job>>, loaded: &AtomicBool) {
    loaded.store(true, Ordering::Relaxed);
    while let Ok(mut job) = jobs.recv() {
        let Some(request) = job.request() else { continue };
        if !job.keep_going() {
            job.finish(Ok(String::new()));
            continue;
        }
        let mut request = request;
        let result = loop {
            let result = llm.generate(&request, &mut |piece| {
                job.piece(piece);
                job.keep_going()
            });
            match result {
                Ok(reply) if job.keep_going() => match job.follow_up(&reply) {
                    Some(next) => request = next,
                    None => break Ok(reply),
                },
                other => break other,
            }
        };
        job.finish(result.map_err(ChatError::Failed));
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
