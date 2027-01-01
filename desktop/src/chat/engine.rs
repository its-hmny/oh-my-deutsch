//! The chat model's threads. Each *lane* loads the model once, then answers
//! [`Job`]s one at a time, in the order they came, for every open conversation.
//! The model itself is behind [`Llm`], so the tests can run the engine on a fake one.
//!
//! The local model has one lane for both roles: it can only write one thing at a
//! time. A cloud model has two, one per [`Role`], so the Tutor checks a message
//! while the Partner replies to it.
//!
//! The model stays loaded while a conversation holds the [`Engine`]; the last
//! one to close unloads it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::thread::JoinHandle;

use super::{Backend, ChatError, Role};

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
    /// The JSON schema the reply must follow; `None` for free text.
    pub schema: Option<Schema>,
    pub max_tokens: usize,
}

/// A JSON schema for a reply, in two strengths.
#[derive(Clone, Debug, PartialEq)]
pub struct Schema {
    /// What the local model's grammar is made from. It can pin values per request
    /// (`const`, `prefixItems`), which the cloud's structured outputs don't take.
    pub exact: String,
    /// The same shape for the cloud, with nothing pinned, so the provider compiles
    /// it once; what `exact` pinned is checked after the fact. `None` when `exact`
    /// pins nothing.
    pub general: Option<String>,
}

impl Schema {
    /// A schema that pins nothing.
    pub fn plain(json: &str) -> Self {
        Self { exact: json.to_string(), general: None }
    }

    /// The schema for a cloud model.
    pub fn for_cloud(&self) -> &str {
        self.general.as_deref().unwrap_or(&self.exact)
    }
}

/// Tokens a request used, as the provider counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Read, including what came from the provider's cache.
    pub input: u64,
    /// Written, including any thinking.
    pub output: u64,
}

/// A loaded model.
pub trait Llm {
    /// Writes the reply to `request`, passing each new piece of text to `on_piece`,
    /// and stops early when that returns `false`. Returns the reply so far.
    fn generate(&mut self, request: &Request, on_piece: &mut dyn FnMut(&str) -> bool) -> Result<String, ChatError>;

    /// The tokens the last [`Self::generate`] used, for a model that's paid by them.
    fn usage(&self) -> Option<Usage> {
        None
    }
}

/// Loads a model and runs the function it's given with it, until that returns.
/// Returns why the model couldn't be loaded.
pub type Loader = Box<dyn FnOnce(&mut dyn FnMut(&mut dyn Llm)) -> Result<(), String> + Send>;

/// One reply to write. Dropping a job that hasn't [`finished`](Job::finish)
/// means the engine stopped.
pub trait Job: Send {
    /// Which role's lane it waits in.
    fn role(&self) -> Role;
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
    /// The tokens a request of the job used, after each one, for a paid model.
    fn used(&mut self, _usage: Usage) {}
    fn finish(self: Box<Self>, result: Result<String, ChatError>);
}

/// The chat model's threads, shared by the open conversations.
pub struct Engine {
    /// One queue per lane: one for both roles, or the Partner's and the Tutor's.
    lanes: Vec<Sender<Box<dyn Job>>>,
    /// How many lanes have loaded their model.
    loaded: Arc<AtomicUsize>,
}

/// The engine of a backend while a conversation holds it, and its threads. A
/// conversation on the same backend (model, or provider, model and key) shares it.
static SHARED: Mutex<Option<Running>> = Mutex::new(None);

struct Running {
    backend: Backend,
    engine: Weak<Engine>,
    threads: Vec<JoinHandle<()>>,
}

impl Engine {
    /// An engine of its own, outside [`Self::shared`], for the tests.
    #[cfg(test)]
    pub fn start(lanes: Vec<Loader>) -> Arc<Self> {
        Self::spawn(lanes).0
    }

    /// Starts a thread per lane, which loads the model with its loader: one lane
    /// for both roles, or two, the Partner's and the Tutor's. A lane whose thread
    /// couldn't start fails every job as stopped.
    fn spawn(loaders: Vec<Loader>) -> (Arc<Self>, Vec<JoinHandle<()>>) {
        debug_assert!(matches!(loaders.len(), 1 | 2), "one lane, or one per role");
        let loaded = Arc::new(AtomicUsize::new(0));
        let mut lanes = Vec::new();
        let mut threads = Vec::new();
        for (lane, loader) in loaders.into_iter().enumerate() {
            let (jobs, receiver) = mpsc::channel::<Box<dyn Job>>();
            let flag = loaded.clone();
            let thread = std::thread::Builder::new().name(format!("chat-model-{lane}")).spawn(move || {
                let result = loader(&mut |llm| serve(llm, &receiver, &flag));
                if let Err(reason) = result {
                    // Everything sent before and after fails the same way, until the conversations close.
                    for job in receiver {
                        job.finish(Err(ChatError::LoadFailed(reason.clone())));
                    }
                }
            });
            lanes.push(jobs);
            threads.extend(thread.ok());
        }
        (Arc::new(Self { lanes, loaded }), threads)
    }

    /// The engine for `backend`: the one already running, or a new one with a lane
    /// per loader that `lanes` makes.
    pub fn shared(backend: &Backend, lanes: impl FnOnce() -> Vec<Loader>) -> Arc<Self> {
        let mut shared = SHARED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(running) = shared.as_mut() {
            if running.backend == *backend
                && let Some(engine) = running.engine.upgrade()
            {
                return engine;
            }
            // A closed local engine's thread stops within a token; wait for it to free
            // the model, so two copies are never in memory at once. A cloud engine holds
            // no model, and its threads end when their request does.
            if running.engine.strong_count() == 0 && matches!(running.backend, Backend::Local(_)) {
                for thread in running.threads.drain(..) {
                    let _ = thread.join();
                }
            }
        }
        let (engine, threads) = Self::spawn(lanes());
        *shared = Some(Running { backend: backend.clone(), engine: Arc::downgrade(&engine), threads });
        engine
    }

    /// Whether the model has loaded, in every lane.
    pub fn is_loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed) >= self.lanes.len()
    }

    /// Queues `job` after the ones already sent to its lane.
    pub fn submit(&self, job: Box<dyn Job>) {
        let lane = match job.role() {
            Role::Tutor if self.lanes.len() > 1 => 1,
            _ => 0,
        };
        if let Err(mpsc::SendError(job)) = self.lanes[lane].send(job) {
            job.finish(Err(ChatError::Stopped));
        }
    }
}

/// Answers jobs until every [`Engine`] handle is gone.
fn serve(llm: &mut dyn Llm, jobs: &Receiver<Box<dyn Job>>, loaded: &AtomicUsize) {
    loaded.fetch_add(1, Ordering::Relaxed);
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
            if let Some(usage) = llm.usage() {
                job.used(usage);
            }
            match result {
                Ok(reply) if job.keep_going() => match job.follow_up(&reply) {
                    Some(next) => request = next,
                    None => break Ok(reply),
                },
                other => break other,
            }
        };
        job.finish(result);
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
