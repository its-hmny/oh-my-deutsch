//! The chat model on llama.cpp, in the app's own process: on the GPU with Metal on
//! Apple Silicon and with Vulkan on Windows and Linux, on the CPU when there's no
//! GPU it can use or the learner turned it off. llama.cpp is compiled into the app
//! (`llama-cpp-2`), so the model file is the only thing to download.
//!
//! One context holds two sequences, one per [`Role`]. Each remembers the tokens
//! it last read, and a request only reads from where it stops matching: the
//! Partner's next turn reads just the new messages, and every Tutor check reuses
//! the system prompt.

use std::collections::HashMap;
use std::ffi::CString;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaChatTemplate, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::token::data::LlamaTokenData;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;
use llama_cpp_2::{LlamaBackendDeviceType, list_llama_ggml_backend_devices};

use super::engine::{Author, Llm, Loader, Request};
use super::{ChatError, Role};

/// Tokens each role's sequence holds: the prompt, the kept history and the reply.
const CONTEXT_PER_ROLE: u32 = 4096;

/// Every layer on the GPU, when it shares the computer's memory or is Apple's.
const GPU_LAYERS: u32 = 999;

/// What llama.cpp leaves free on a graphics card when it fits the layers into its
/// memory, for the rest of the system and the window.
const GPU_MARGIN: usize = 512 << 20;

/// `GGML_LOG_LEVEL_ERROR`, for fitting the layers quietly. A `u8` converts into
/// `ggml_log_level`, which is a `u32` on Linux and macOS and an `i32` with MSVC.
const LOG_ERRORS: u8 = 4;

/// Tokens read per decode call.
const BATCH: u32 = 512;

/// Gemma's control tokens as text. The prompt is tokenized with them parsed, for
/// the chat template's turns, so they're taken out of the messages themselves:
/// a learner typing `<end_of_turn>` must not end the turn.
const CONTROL: &[&str] = &[
    "<start_of_turn>",
    "<end_of_turn>",
    "<|turn>",
    "<turn|>",
    "<|channel>",
    "<channel|>",
    "<|think|>",
    "<bos>",
    "<eos>",
    "<pad>",
    "<unk>",
    "<mask>",
];

/// The Partner's sampling: Gemma's recommended top-k and top-p, a little cooler than its
/// temperature of 1.0 so beginners get plainer German.
const TOP_K: i32 = 64;
const TOP_P: f32 = 0.95;
const TEMPERATURE: f32 = 0.8;

/// The process's llama.cpp backend; it can be set up only once.
fn backend() -> Result<&'static LlamaBackend, String> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            // llama.cpp logs every load in detail on stderr; keep it quiet.
            llama_cpp_2::send_logs_to_tracing(llama_cpp_2::LogOptions::default().with_logs_enabled(false));
            LlamaBackend::init().map_err(|err| err.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The GBNF grammar for a JSON schema, made once per schema.
pub(super) fn grammar(schema: &str) -> Result<String, String> {
    static MADE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let mut made = MADE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let made = made.get_or_insert_with(HashMap::new);
    if let Some(grammar) = made.get(schema) {
        return Ok(grammar.clone());
    }
    let grammar = llama_cpp_2::json_schema_to_grammar(schema).map_err(|err| err.to_string())?;
    // An explanation's schema differs with every message; keep only the few that repeat.
    if made.len() > 16 {
        made.clear();
    }
    made.insert(schema.to_string(), grammar.clone());
    Ok(grammar)
}

/// Whether to run the model on a GPU when there is one (Settings › Chat model).
/// Read at each load.
static USE_GPU: AtomicBool = AtomicBool::new(true);

pub fn use_gpu() -> bool {
    USE_GPU.load(Ordering::Relaxed)
}

/// Takes effect the next time the model loads.
pub fn set_use_gpu(on: bool) {
    USE_GPU.store(on, Ordering::Relaxed);
}

/// A GPU llama.cpp can run the model on.
#[derive(Clone, Debug, PartialEq)]
pub struct Gpu {
    /// llama.cpp's index of the device.
    index: usize,
    /// As the driver names it, e.g. `Intel(R) Iris(R) Xe Graphics (TGL GT2)`.
    pub name: String,
    /// A graphics card with its own memory, rather than one sharing the computer's.
    dedicated: bool,
    /// Vulkan or Metal.
    pub api: String,
}

/// The GPU the model runs on when [`use_gpu`]: a graphics card before one built
/// into the processor. Sets up llama.cpp the first time, which can take a moment.
pub fn gpu() -> Option<Gpu> {
    static GPU: OnceLock<Option<Gpu>> = OnceLock::new();
    GPU.get_or_init(|| {
        backend().ok()?;
        let devices = list_llama_ggml_backend_devices();
        let pick = |kind| devices.iter().find(|device| device.device_type == kind);
        let (device, dedicated) = match pick(LlamaBackendDeviceType::Gpu) {
            Some(device) => (device, true),
            None => (pick(LlamaBackendDeviceType::IntegratedGpu)?, false),
        };
        Some(Gpu { index: device.index, name: device.description.clone(), dedicated, api: device.backend.clone() })
    })
    .clone()
}

/// Where the model ran the last time it loaded.
#[derive(Clone, Debug, PartialEq)]
pub enum Placement {
    Gpu(Gpu),
    /// On the CPU, and why not on the GPU when one was asked for and found.
    Cpu {
        gpu_failed: Option<String>,
    },
}

static PLACEMENT: Mutex<Option<Placement>> = Mutex::new(None);

/// Where the model ran the last time it loaded, if it has.
pub fn placement() -> Option<Placement> {
    PLACEMENT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

fn placed(placement: Placement) {
    *PLACEMENT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(placement);
}

/// Loads the GGUF model at `path`, for [`super::engine::Engine`]: on the GPU when
/// there is one and [`use_gpu`], otherwise, or when that fails (out of memory, a
/// driver that won't), on the CPU.
pub fn loader(path: PathBuf) -> Loader {
    Box::new(move |serve| {
        let backend = backend()?;
        let mut gpu_failed = None;
        if let Some(gpu) = gpu().filter(|_| use_gpu()) {
            match load(backend, &path, Some(&gpu)) {
                Ok(model) => match Llama::new(backend, &model, Some(&gpu)) {
                    Ok(mut llama) => {
                        placed(Placement::Gpu(gpu));
                        serve(&mut llama);
                        return Ok(());
                    }
                    Err(err) => gpu_failed = Some(err),
                },
                Err(err) => gpu_failed = Some(err),
            }
            eprintln!("[chat] the model couldn't run on {}, so it runs on the CPU: {gpu_failed:?}", gpu.name);
        }
        let model = load(backend, &path, None)?;
        let mut llama = Llama::new(backend, &model, None)?;
        placed(Placement::Cpu { gpu_failed });
        serve(&mut llama);
        Ok(())
    })
}

/// The model's weights, on `gpu` or, without one, the CPU.
fn load(backend: &LlamaBackend, path: &Path, gpu: Option<&Gpu>) -> Result<LlamaModel, String> {
    let error = |err: &dyn std::fmt::Display| err.to_string();
    let params = match gpu {
        // Only the GPU picked, rather than splitting the layers over every GPU there is.
        Some(gpu) => LlamaModelParams::default().with_devices(&[gpu.index]).map_err(|err| error(&err))?,
        // No devices at all, so nothing runs on a GPU, not even part of reading a long prompt.
        None => LlamaModelParams::default().with_devices(&[]).map_err(|err| error(&err))?.with_n_gpu_layers(0),
    };
    // A graphics card's own memory may be too small for the whole model: llama.cpp works
    // out how many layers fit, and the rest stay on the CPU.
    let fit = gpu.filter(|gpu| gpu.dedicated && gpu.api == "Vulkan");
    let params = if gpu.is_some() && fit.is_none() { params.with_n_gpu_layers(GPU_LAYERS) } else { params };
    let mut params = std::pin::pin!(params);
    if let Some(gpu) = fit {
        let path = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|err| error(&err))?;
        let mut margins = vec![GPU_MARGIN; llama_cpp_2::max_devices()];
        let mut context = context_params(Some(gpu));
        let n_ctx = CONTEXT_PER_ROLE * 2;
        params
            .as_mut()
            .fit_params(&path, &mut context, &mut margins, n_ctx, LOG_ERRORS.into())
            .map_err(|err| error(&err))?;
    }
    LlamaModel::load_from_file(backend, path, &params).map_err(|err| error(&err))
}

/// The context: two sequences of [`CONTEXT_PER_ROLE`] tokens each, computed on
/// `gpu` or, without one, only on the CPU.
fn context_params(gpu: Option<&Gpu>) -> LlamaContextParams {
    // One thread per physical core: a core's second hardware thread makes generating
    // slower, not faster (on a 4-core, 8-thread i7, 4 threads gave about 105 ms a token,
    // 8 threads about 145).
    let threads = num_cpus::get_physical().clamp(1, 8) as i32;
    LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(CONTEXT_PER_ROLE * 2))
        .with_n_seq_max(2)
        // Each sequence gets its own half of the context.
        .with_kv_unified(false)
        // Gemma's sliding-window layers forget old tokens unless the whole window is kept,
        // and reusing a kept prompt needs them.
        .with_swa_full(true)
        .with_n_batch(BATCH)
        .with_n_threads(threads)
        .with_n_threads_batch(threads)
        .with_offload_kqv(gpu.is_some())
        .with_op_offload(gpu.is_some())
}

struct Llama<'m> {
    model: &'m LlamaModel,
    context: LlamaContext<'m>,
    template: LlamaChatTemplate,
    /// The model writes turns as Gemma 4 does, which llama.cpp's built-in templates don't know.
    gemma4: bool,
    /// What each role's sequence holds, by [`seq`].
    kept: [Vec<LlamaToken>; 2],
}

/// The sequence a role's tokens live in.
fn seq(role: Role) -> usize {
    match role {
        Role::Partner => 0,
        Role::Tutor => 1,
    }
}

impl<'m> Llama<'m> {
    fn new(backend: &LlamaBackend, model: &'m LlamaModel, gpu: Option<&Gpu>) -> Result<Self, String> {
        let context = model.new_context(backend, context_params(gpu)).map_err(|err| err.to_string())?;
        let template = model.chat_template(None).map_err(|err| err.to_string())?;
        let gemma4 = template.to_str().is_ok_and(|template| template.contains("<|turn>"));
        Ok(Self { model, context, template, gemma4, kept: [Vec::new(), Vec::new()] })
    }

    /// The request's turns as the model's prompt, in tokens.
    fn prompt(&self, request: &Request) -> Result<Vec<LlamaToken>, String> {
        if self.gemma4 {
            return Ok(self.model.vocab().tokenize(gemma4_prompt(&request.turns).as_bytes(), true, true));
        }
        let messages = request
            .turns
            .iter()
            .map(|(author, text)| LlamaChatMessage::new(author.as_str().into(), plain(text)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| err.to_string())?;
        let text = self.model.apply_chat_template(&self.template, &messages, true).map_err(|err| err.to_string())?;
        Ok(self.model.vocab().tokenize(text.as_bytes(), true, true))
    }

    /// Makes `role`'s sequence hold `prompt`, reading only what differs from what it
    /// held. Leaves the logits of the prompt's last token for sampling.
    fn read(&mut self, role: Role, prompt: &[LlamaToken]) -> Result<(), String> {
        let id = seq(role);
        let kept = &mut self.kept[id];
        // Keep one token to read, so there are logits to sample from.
        let mut common = common_prefix(kept, prompt).min(prompt.len().saturating_sub(1));
        let seq_id = Some(id as u32);
        let removed = self.context.clear_kv_cache_seq(seq_id, Some(common as u32), None).map_err(|e| e.to_string())?;
        if !removed {
            self.context.clear_kv_cache_seq(seq_id, None, None).map_err(|e| e.to_string())?;
            common = 0;
        }
        kept.truncate(common);

        let mut batch = LlamaBatch::new(BATCH as usize, 1);
        for (start, chunk) in prompt[common..].chunks(BATCH as usize).enumerate() {
            batch.clear();
            let offset = common + start * BATCH as usize;
            for (i, &token) in chunk.iter().enumerate() {
                let last = offset + i + 1 == prompt.len();
                batch.add(token, (offset + i) as i32, &[id as i32], last).map_err(|e| e.to_string())?;
            }
            self.context.decode(&mut batch).map_err(|e| e.to_string())?;
            self.kept[id].extend_from_slice(chunk);
        }
        Ok(())
    }

    /// Picks the next token. With a grammar, the model's own pick is kept when the
    /// grammar allows it; only otherwise is the grammar applied to the whole
    /// vocabulary, which is slow with Gemma's 262,000 tokens.
    fn pick(&self, sampler: &mut LlamaSampler, grammar: Option<&mut LlamaSampler>) -> LlamaToken {
        let token = sampler.sample(&self.context, -1);
        let Some(grammar) = grammar else { return token };
        let mut one = LlamaTokenDataArray::new(vec![LlamaTokenData::new(token, 1.0, 0.0)], false);
        one.apply_sampler(grammar);
        let token = if one.data[0].logit().is_finite() {
            token
        } else {
            let mut all = self.context.token_data_array_ith(-1);
            all.apply_sampler(grammar);
            all.sample_token_greedy()
        };
        grammar.accept(token);
        token
    }
}

impl Llm for Llama<'_> {
    fn generate(&mut self, request: &Request, on_piece: &mut dyn FnMut(&str) -> bool) -> Result<String, ChatError> {
        let prompt = self.prompt(request)?;
        let room = CONTEXT_PER_ROLE as usize;
        if prompt.len() + request.max_tokens > room {
            return Err(ChatError::Failed(format!("the chat is too long for the model ({} tokens)", prompt.len())));
        }
        self.read(request.role, &prompt)?;

        let mut grammar = match &request.schema {
            Some(schema) => Some(
                LlamaSampler::grammar(self.model, &grammar(&schema.exact)?, "root").map_err(|err| err.to_string())?,
            ),
            None => None,
        };
        let mut sampler = if grammar.is_some() {
            LlamaSampler::greedy()
        } else {
            LlamaSampler::chain_simple([
                LlamaSampler::top_k(TOP_K),
                LlamaSampler::top_p(TOP_P, 1),
                LlamaSampler::temp(TEMPERATURE),
                LlamaSampler::dist(fastrand::u32(..)),
            ])
        };

        let id = seq(request.role);
        let model = self.model;
        let vocab = model.vocab();
        let mut reply = String::new();
        let mut bytes = Vec::new();
        let mut batch = LlamaBatch::new(1, 1);
        for _ in 0..request.max_tokens {
            let token = self.pick(&mut sampler, grammar.as_mut());
            if vocab.is_eog(token) {
                break;
            }
            bytes.extend(vocab.token_to_piece(token, false, None));
            let piece = take_utf8(&mut bytes);
            reply.push_str(&piece);

            let position = self.kept[id].len() as i32;
            batch.clear();
            batch.add(token, position, &[id as i32], true).map_err(|e| e.to_string())?;
            self.context.decode(&mut batch).map_err(|e| e.to_string())?;
            self.kept[id].push(token);

            if !piece.is_empty() && !on_piece(&piece) {
                break;
            }
        }
        Ok(reply)
    }
}

/// The turns in Gemma 4's chat format, with thinking off: each turn
/// `<|turn>role` … `<turn|>`, the system prompt in a turn of its own, and then the
/// start of the model's turn. The beginning-of-text token comes from tokenizing.
fn gemma4_prompt(turns: &[(Author, String)]) -> String {
    let mut text = String::new();
    for (author, message) in turns {
        let role = match author {
            Author::System => "system",
            Author::User => "user",
            Author::Model => "model",
        };
        text.push_str(&format!("<|turn>{role}\n{}<turn|>\n", plain(message).trim()));
    }
    text.push_str("<|turn>model\n");
    text
}

/// `text` without control tokens.
fn plain(text: &str) -> String {
    CONTROL.iter().fold(text.to_string(), |text, control| text.replace(control, ""))
}

/// How many tokens `a` and `b` start with in common.
fn common_prefix(a: &[LlamaToken], b: &[LlamaToken]) -> usize {
    a.iter().zip(b).take_while(|(a, b)| a == b).count()
}

/// Takes the complete UTF-8 characters off the front of `bytes`, leaving a
/// character a token split in half for the next token to finish.
fn take_utf8(bytes: &mut Vec<u8>) -> String {
    let valid = match std::str::from_utf8(bytes) {
        Ok(text) => text.len(),
        // An invalid byte can't be finished by the next token; replace it and go on.
        Err(err) if err.error_len().is_some() => {
            let text = String::from_utf8_lossy(bytes).into_owned();
            bytes.clear();
            return text;
        }
        Err(err) => err.valid_up_to(),
    };
    String::from_utf8(bytes.drain(..valid).collect()).expect("checked above")
}

#[cfg(not(target_os = "macos"))]
#[path = "vulkan.rs"]
mod vulkan;

#[cfg(test)]
#[path = "llama_tests.rs"]
mod tests;
