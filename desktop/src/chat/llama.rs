//! The chat model on llama.cpp, in the app's own process: on the GPU with Metal on
//! Apple Silicon, on the CPU elsewhere. llama.cpp is compiled into the app
//! (`llama-cpp-2`), so the model file is the only thing to download.
//!
//! One context holds two sequences, one per [`Role`]. Each remembers the tokens
//! it last read, and a request only reads from where it stops matching: the
//! Partner's next turn reads just the new messages, and every Tutor check reuses
//! the system prompt.

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::PathBuf;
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

use super::engine::{Author, Llm, Loader, Request};
use super::{ChatError, Role};

/// Tokens each role's sequence holds: the prompt, the kept history and the reply.
const CONTEXT_PER_ROLE: u32 = 4096;

/// Every layer on the GPU where there is one; the CPU build ignores it.
const GPU_LAYERS: u32 = 999;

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

/// Loads the GGUF model at `path`, for [`super::engine::Engine`].
pub fn loader(path: PathBuf) -> Loader {
    Box::new(move |serve| {
        let backend = backend()?;
        let params = LlamaModelParams::default().with_n_gpu_layers(GPU_LAYERS);
        let model = LlamaModel::load_from_file(backend, &path, &params).map_err(|err| err.to_string())?;
        let mut llama = Llama::new(backend, &model)?;
        serve(&mut llama);
        Ok(())
    })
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
    fn new(backend: &LlamaBackend, model: &'m LlamaModel) -> Result<Self, String> {
        // One thread per physical core: a core's second hardware thread makes generating
        // slower, not faster (on a 4-core, 8-thread i7, 4 threads gave about 105 ms a token,
        // 8 threads about 145).
        let threads = num_cpus::get_physical().clamp(1, 8) as i32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT_PER_ROLE * 2))
            .with_n_seq_max(2)
            // Each sequence gets its own half of the context.
            .with_kv_unified(false)
            // Gemma's sliding-window layers forget old tokens unless the whole window is kept,
            // and reusing a kept prompt needs them.
            .with_swa_full(true)
            .with_n_batch(BATCH)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let context = model.new_context(backend, params).map_err(|err| err.to_string())?;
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

#[cfg(test)]
#[path = "llama_tests.rs"]
mod tests;
