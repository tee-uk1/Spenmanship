//! whisper.cpp engine (via whisper-rs).

use super::{is_non_speech, Segment, SpeechEngine, SttOptions};
use anyhow::{anyhow, Context, Result};
use parking_lot::Mutex;
use std::path::Path;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

pub struct WhisperEngine {
    _ctx: WhisperContext,
    state: Mutex<WhisperState>,
    english_only: bool,
}

impl WhisperEngine {
    pub fn load(path: &Path, english_only: bool) -> Result<Self> {
        // Route whisper.cpp's own console output away (it is noisy).
        whisper_rs::install_logging_hooks();
        let mut params = WhisperContextParameters::default();
        params.use_gpu(cfg!(feature = "gpu"));
        params.flash_attn(cfg!(feature = "gpu"));
        let ctx = WhisperContext::new_with_params(path, params)
            .map_err(|e| anyhow!("Could not load the speech model: {e:?}"))?;
        let state = ctx
            .create_state()
            .map_err(|e| anyhow!("Could not prepare the speech model: {e:?}"))?;
        Ok(Self { _ctx: ctx, state: Mutex::new(state), english_only })
    }
}

fn thread_count() -> i32 {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    // Leave a core free for the UI and the target app; whisper scales poorly past ~8.
    (n.saturating_sub(1)).clamp(1, 8) as i32
}

/// Whisper normally encodes a fixed 30 s window (1500 frames) even for a 5 s
/// clip. For short clips, encode only what is needed (plus headroom): several
/// times faster, with the same accuracy in our tests.
fn audio_ctx_for(samples: usize) -> Option<i32> {
    const FULL: f64 = 1500.0;
    let secs = samples as f64 / 16_000.0;
    if secs >= 28.0 {
        return None;
    }
    let frames = ((secs + 2.0) / 30.0 * FULL).ceil() as i32;
    // Round up to a multiple of 64 and never go below ~6 s of context.
    let frames = ((frames + 63) / 64 * 64).max(320);
    (frames < FULL as i32).then_some(frames)
}

impl SpeechEngine for WhisperEngine {
    fn english_only(&self) -> bool {
        self.english_only
    }

    fn transcribe(&self, audio: &[f32], opts: &SttOptions) -> Result<Vec<Segment>> {
        let strategy = if opts.accurate {
            SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 }
        } else {
            SamplingStrategy::Greedy { best_of: 1 }
        };
        let mut params = FullParams::new(strategy);
        params.set_n_threads(thread_count());
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_suppress_nst(true);
        params.set_temperature(0.0);
        if let Some(ctx) = audio_ctx_for(audio.len()) {
            params.set_audio_ctx(ctx);
        }

        let lang = if self.english_only {
            Some("en".to_string())
        } else {
            opts.language.clone().or_else(|| Some("auto".into()))
        };
        params.set_language(lang.as_deref());
        if let Some(p) = opts.prompt.as_deref().filter(|p| !p.is_empty()) {
            params.set_initial_prompt(p);
        }

        let mut state = self.state.lock();
        state
            .full(params, audio)
            .map_err(|e| anyhow!("Speech recognition failed: {e:?}"))?;

        let mut out = Vec::new();
        for i in 0..state.full_n_segments() {
            let seg = state.get_segment(i).context("missing segment")?;
            let text = seg.to_str_lossy().map(|s| s.into_owned()).unwrap_or_default();
            if is_non_speech(&text) {
                continue;
            }
            out.push(Segment {
                text,
                // whisper timestamps are in 10 ms units
                start_ms: (seg.start_timestamp().max(0) * 10) as u32,
                end_ms: (seg.end_timestamp().max(0) * 10) as u32,
            });
        }
        Ok(out)
    }
}
