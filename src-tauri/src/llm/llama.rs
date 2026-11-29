//! llama.cpp engine (via llama-cpp-2), running inside the app.
//!
//! Speed trick: the instructions and examples at the start of every request are
//! the same, so one llama.cpp context stays open and remembers them (its "KV
//! cache"). Each request only processes the tokens that differ from last time,
//! which roughly halves the time per dictation on a CPU.

use super::{Generation, LlmEngine, Role};
use anyhow::{anyhow, bail, Context, Result};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaChatTemplate, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use once_cell::sync::OnceCell;
use parking_lot::Mutex;
use std::num::NonZeroU32;
use std::path::Path;
use std::time::Instant;

/// llama.cpp's backend may only be initialised once per process.
static BACKEND: OnceCell<LlamaBackend> = OnceCell::new();

fn backend() -> Result<&'static LlamaBackend> {
    BACKEND.get_or_try_init(|| {
        let mut b = LlamaBackend::init().map_err(|e| anyhow!("Could not start the AI engine: {e}"))?;
        b.void_logs(); // llama.cpp is very chatty on stderr
        Ok(b)
    })
}

/// Enough for a long dictation (a few hundred words) plus instructions, twice over.
const N_CTX: u32 = 4096;

/// The open context plus the tokens currently held in its cache.
struct Session {
    ctx: LlamaContext<'static>,
    cached: Vec<LlamaToken>,
}

// SAFETY: a llama.cpp context may be used from any thread, just not from two at
// once. It's only ever touched while holding `LlamaEngine::session`'s lock.
unsafe impl Send for Session {}

pub struct LlamaEngine {
    // Field order matters: `session` borrows `model`, so it must be dropped first
    // (Rust drops fields top to bottom).
    session: Mutex<Option<Session>>,
    template: LlamaChatTemplate,
    model: Box<LlamaModel>,
}

fn thread_count() -> i32 {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    (n.saturating_sub(1)).clamp(1, 8) as i32
}

impl LlamaEngine {
    pub fn load(path: &Path) -> Result<Self> {
        let backend = backend()?;
        let gpu_layers = if cfg!(feature = "gpu") { 999 } else { 0 };
        let params = LlamaModelParams::default().with_n_gpu_layers(gpu_layers);
        let model = LlamaModel::load_from_file(backend, path, &params)
            .map_err(|e| anyhow!("Could not load the AI model: {e}"))?;
        let template = model
            .chat_template(None)
            .map_err(|e| anyhow!("The AI model has no chat template: {e}"))?;
        Ok(Self { session: Mutex::new(None), template, model: Box::new(model) })
    }

    fn new_session(&self) -> Result<Session> {
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(N_CTX))
            .with_n_batch(N_CTX)
            .with_n_threads(thread_count())
            .with_n_threads_batch(thread_count());
        let ctx = self
            .model
            .new_context(backend()?, params)
            .map_err(|e| anyhow!("Could not prepare the AI model: {e}"))?;
        // SAFETY: the model is boxed (it never moves) and outlives the session:
        // see the field order of `LlamaEngine`.
        let ctx: LlamaContext<'static> = unsafe { std::mem::transmute(ctx) };
        Ok(Session { ctx, cached: Vec::new() })
    }
}

impl LlmEngine for LlamaEngine {
    fn chat(&self, messages: &[(Role, String)], gen: &Generation) -> Result<String> {
        let started = Instant::now();
        let messages = messages
            .iter()
            .map(|(role, text)| LlamaChatMessage::new(role.as_str().into(), text.clone()))
            .collect::<Result<Vec<_>, _>>()?;
        let prompt = self.model.apply_chat_template(&self.template, &messages, true)?;
        let vocab = self.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
        if tokens.len() + gen.max_tokens >= N_CTX as usize {
            bail!("text too long for the AI model ({} tokens)", tokens.len());
        }

        let mut guard = self.session.lock();
        if guard.is_none() {
            *guard = Some(self.new_session()?);
        }
        let session = guard.as_mut().unwrap();

        // Reuse the part of the cache that matches this prompt (always leaving
        // at least one token to process, so there are fresh logits to sample).
        let mut keep = session.cached.iter().zip(&tokens).take_while(|(a, b)| a == b).count();
        keep = keep.min(tokens.len() - 1);
        session.ctx.clear_kv_cache_seq(Some(0), Some(keep as u32), None)?;
        session.cached.truncate(keep);

        let result = generate(session, &vocab, &tokens[keep..], keep, gen, started);
        if result.is_err() {
            // Don't trust a half-finished cache next time.
            session.ctx.clear_kv_cache();
            session.cached.clear();
        }
        log::debug!("llm: reused {keep}/{} prompt tokens, {} ms", tokens.len(), started.elapsed().as_millis());
        result
    }
}

fn generate(
    session: &mut Session,
    vocab: &llama_cpp_2::vocab::LlamaVocab<'_>,
    new_tokens: &[LlamaToken],
    start: usize,
    gen: &Generation,
    started: Instant,
) -> Result<String> {
    let mut batch = LlamaBatch::new(N_CTX as usize, 1);
    let last = new_tokens.len() - 1;
    for (i, t) in new_tokens.iter().enumerate() {
        batch.add(*t, (start + i) as i32, &[0], i == last)?;
    }
    session.ctx.decode(&mut batch).context("AI model failed to read the text")?;
    session.cached.extend_from_slice(new_tokens);

    let mut sampler = LlamaSampler::greedy();
    let mut out = Vec::<u8>::new();
    for _ in 0..gen.max_tokens {
        let token = sampler.sample(&session.ctx, batch.n_tokens() - 1);
        sampler.accept(token);
        if vocab.is_eog(token) {
            return Ok(String::from_utf8_lossy(&out).into_owned());
        }
        out.extend(vocab.token_to_piece(token, false, None));
        if started.elapsed() > gen.deadline {
            bail!("the AI model took too long ({} ms)", started.elapsed().as_millis());
        }
        batch.clear();
        batch.add(token, session.cached.len() as i32, &[0], true)?;
        session.ctx.decode(&mut batch).context("AI model failed while writing")?;
        session.cached.push(token);
    }
    bail!("the AI model's answer ran past its length limit")
}
