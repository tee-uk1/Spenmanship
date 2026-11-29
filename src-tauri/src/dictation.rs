//! The dictation pipeline:
//! hotkey -> capture -> trim -> speech-to-text -> cleanup -> insert at cursor.

use crate::audio::process;
use crate::cleanup::{self, CleanupOptions};
use crate::context;
use crate::indicator;
use crate::insert;
use crate::llm::{self, llama::LlamaEngine, LlmEngine};
use crate::models;
use crate::personal;
use crate::settings::{EmailFormatting, HistoryKeep, Settings};
use crate::state::{AppState, EngineStatus, Phase};
use crate::store::NewHistory;
use crate::stt::{whisper::WhisperEngine, SpeechEngine, SttOptions};
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// A press shorter than this starts hands-free mode instead of push-to-talk.
const TAP_MS: u128 = 350;
/// Silence this long after a sentence starts a new paragraph (email formatting).
const PARAGRAPH_PAUSE_MS: u32 = 1200;

/// Nudges Whisper towards full punctuation and normal capitalisation.
const STYLE_PROMPT: &str = "Hi Sam, thanks for the update. I've attached the notes from Tuesday's meeting.";

/// Longest the AI tidy-up may take on one dictation before Spenmanship gives up
/// and types the rule-based version.
const AI_BUDGET: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Serialize)]
pub struct DictationResult {
    pub raw: String,
    pub text: String,
    pub app: String,
    pub audio_ms: u64,
    pub stt_ms: u64,
    /// Time spent on snippets and the AI tidy-up.
    pub ai_ms: u64,
    /// True if the AI tidy-up changed at least one line.
    pub ai: bool,
    pub total_ms: u64,
}

pub fn on_hotkey_pressed(app: &AppHandle) {
    let state = app.state::<AppState>();
    let phase = *state.phase.lock();
    match phase {
        Phase::Idle => start_recording(app),
        Phase::Recording { hands_free: true, .. } => finish(app),
        _ => {}
    }
}

pub fn on_hotkey_released(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut phase = state.phase.lock();
    if let Phase::Recording { started, hands_free: false } = *phase {
        if started.elapsed().as_millis() < TAP_MS {
            *phase = Phase::Recording { started, hands_free: true };
            drop(phase);
            indicator::show(app, "hands_free", "Listening — press again to finish");
        } else {
            drop(phase);
            finish(app);
        }
    }
}

fn start_recording(app: &AppHandle) {
    let state = app.state::<AppState>();
    let engine_ready = state.engine.read().is_some();
    if !engine_ready {
        let msg = match &*state.engine_status.read() {
            EngineStatus::Loading(_) => "Speech model still loading…".to_string(),
            EngineStatus::Error(e) => format!("Speech model problem: {e}"),
            _ => "Download a speech model first".to_string(),
        };
        indicator::show_then_hide(app, "error", msg, Duration::from_secs(3));
        if !matches!(&*state.engine_status.read(), EngineStatus::Loading(_)) {
            crate::show_main_window(app);
        }
        return;
    }

    *state.target.lock() = context::foreground_app();
    let mic = state.settings.read().microphone.clone();
    let level_app = app.clone();
    let result = state.recorder.start(mic, move |level| {
        let _ = level_app.emit_to(indicator::LABEL, "audio-level", level);
    });
    match result {
        Ok(()) => {
            *state.phase.lock() = Phase::Recording { started: Instant::now(), hands_free: false };
            indicator::show(app, "listening", "Listening");
        }
        Err(e) => {
            log::error!("could not start recording: {e:#}");
            indicator::show_then_hide(app, "error", format!("{e:#}"), Duration::from_secs(4));
        }
    }
}

fn finish(app: &AppHandle) {
    let state = app.state::<AppState>();
    {
        let mut phase = state.phase.lock();
        if !matches!(*phase, Phase::Recording { .. }) {
            return;
        }
        *phase = Phase::Processing;
    }
    indicator::show(app, "processing", "Writing");
    let app = app.clone();
    std::thread::Builder::new()
        .name("dictation".into())
        .spawn(move || {
            let outcome = process_recording(&app);
            let state = app.state::<AppState>();
            *state.phase.lock() = Phase::Idle;
            match outcome {
                Ok(Some(result)) => {
                    indicator::show_then_hide(&app, "done", "Done", Duration::from_millis(700));
                    let _ = app.emit("dictation-result", result);
                }
                Ok(None) => {
                    indicator::show_then_hide(&app, "error", "Didn't catch that", Duration::from_secs(2));
                }
                Err(e) => {
                    log::error!("dictation failed: {e:#}");
                    indicator::show_then_hide(&app, "error", format!("{e:#}"), Duration::from_secs(4));
                }
            }
        })
        .expect("spawn dictation thread");
}

fn process_recording(app: &AppHandle) -> anyhow::Result<Option<DictationResult>> {
    let t0 = Instant::now();
    let state = app.state::<AppState>();
    let captured = state.recorder.stop()?;
    let audio = captured.to_16k();
    let audio_ms = audio.len() as u64 * 1000 / crate::audio::TARGET_RATE as u64;
    let prepared = process::prepare(&audio, PARAGRAPH_PAUSE_MS);
    if prepared.silent {
        return Ok(None);
    }

    let settings = state.settings.read().clone();
    let engine = state.engine.read().clone().ok_or_else(|| anyhow::anyhow!("No speech model loaded"))?;
    let words = state.store.dictionary().unwrap_or_else(|e| {
        log::warn!("could not read the dictionary: {e:#}");
        Vec::new()
    });
    let opts = SttOptions {
        language: (settings.language != "auto").then(|| settings.language.clone()),
        prompt: Some(personal::whisper_prompt(STYLE_PROMPT, &words)),
        accurate: settings.accurate_decoding,
    };
    let t_stt = Instant::now();
    let segments = engine.transcribe(&prepared.audio, &opts)?;
    let stt_ms = t_stt.elapsed().as_millis() as u64;

    let target = state.target.lock().clone();
    let email = match settings.email_formatting {
        EmailFormatting::Always => true,
        EmailFormatting::Off => false,
        EmailFormatting::Auto => target.is_email(),
    };
    let raw = cleanup::join_segments(&segments, &prepared.pauses, email && settings.pause_paragraphs);
    let heard = personal::apply_sounds_like(&raw, &words);
    let rules = cleanup::clean(
        &heard,
        CleanupOptions {
            remove_fillers: settings.remove_fillers,
            spoken_commands: settings.spoken_commands,
            email: false,
        },
    );
    if rules.trim().is_empty() {
        return Ok(None);
    }

    let snippets = state.store.snippets().unwrap_or_default();
    let mut ai_lines = 0;
    let t_ai = Instant::now();
    let mut text = if let Some(snippet) = personal::match_snippet(&rules, &snippets) {
        snippet.body.clone()
    } else {
        let llm = settings.ai_tidy.unwrap_or(false).then(|| state.llm.read().clone()).flatten();
        let tidied = match llm {
            Some(llm) if rules.split_whitespace().count() >= llm::cleanup::MIN_WORDS => {
                indicator::show(app, "processing", "Tidying up");
                let (t, n) = llm::cleanup::tidy_text(&*llm, &rules, &personal::spellings(&words), AI_BUDGET);
                ai_lines = n;
                // The AI may undo a dictionary spelling; put them back.
                personal::apply_sounds_like(&t, &words)
            }
            _ => rules,
        };
        cleanup::finish(&tidied, email)
    };
    let ai_ms = t_ai.elapsed().as_millis() as u64;
    if settings.trailing_space && !text.ends_with('\n') && !text.ends_with(',') {
        text.push(' ');
    }

    insert::insert_text(&text, settings.insert_method)?;

    let result = DictationResult {
        raw,
        text,
        app: target.process,
        audio_ms,
        stt_ms,
        ai_ms,
        ai: ai_lines > 0,
        total_ms: t0.elapsed().as_millis() as u64,
    };
    log::info!(
        "dictated {} ms of audio: speech {} ms, tidy-up {} ms ({} lines by AI), total {} ms",
        result.audio_ms, result.stt_ms, result.ai_ms, ai_lines, result.total_ms
    );
    save_to_history(&state, &settings, &result);
    Ok(Some(result))
}

fn save_to_history(state: &AppState, settings: &Settings, r: &DictationResult) {
    if settings.history_keep == HistoryKeep::Off {
        return;
    }
    let entry = NewHistory {
        app: &r.app,
        raw: &r.raw,
        text: r.text.trim_end(),
        audio_ms: r.audio_ms,
        total_ms: r.total_ms,
        ai: r.ai,
    };
    if let Err(e) = state.store.add_history(&entry) {
        log::warn!("could not save to history: {e:#}");
    }
}

/// Load the chosen speech model on a background thread.
pub fn load_engine(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(model_id) = state.settings.read().model.clone() else {
        set_status(app, EngineStatus::NoModel);
        return;
    };
    let Some(info) = models::find(&model_id) else {
        set_status(app, EngineStatus::NoModel);
        return;
    };
    let Some(path) = models::locate(&state.models_dir, info) else {
        set_status(app, EngineStatus::NoModel);
        return;
    };
    set_status(app, EngineStatus::Loading(info.name.clone()));
    let app = app.clone();
    let name = info.name.clone();
    let english_only = info.english_only;
    std::thread::spawn(move || {
        let t = Instant::now();
        match WhisperEngine::load(&path, english_only) {
            Ok(engine) => {
                let engine: Arc<dyn SpeechEngine> = Arc::new(engine);
                // Warm up so the first real dictation is not slow.
                let _ = engine.transcribe(&vec![0.0; 16_000], &SttOptions::default());
                *app.state::<AppState>().engine.write() = Some(engine);
                log::info!("loaded {name} in {} ms", t.elapsed().as_millis());
                set_status(&app, EngineStatus::Ready(name));
            }
            Err(e) => {
                log::error!("model load failed: {e:#}");
                *app.state::<AppState>().engine.write() = None;
                set_status(&app, EngineStatus::Error(format!("{e:#}")));
            }
        }
    });
}

/// Load (or unload) the AI tidy-up model on a background thread.
pub fn load_llm(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (enabled, id) = {
        let s = state.settings.read();
        (s.ai_tidy.unwrap_or(false), s.llm_model.clone())
    };
    let info = id.as_deref().and_then(models::find).filter(|m| m.is_llm());
    let path = info.and_then(|m| models::locate(&state.models_dir, m));
    let (Some(info), Some(path), true) = (info, path, enabled) else {
        *state.llm.write() = None;
        set_llm_status(app, if enabled { EngineStatus::NoModel } else { EngineStatus::Off });
        return;
    };
    // Already loaded?
    if matches!(&*state.llm_status.read(), EngineStatus::Ready(n) if *n == info.name) && state.llm.read().is_some() {
        return;
    }
    *state.llm.write() = None; // free the old model's memory before loading a new one
    set_llm_status(app, EngineStatus::Loading(info.name.clone()));
    let app = app.clone();
    let name = info.name.clone();
    std::thread::spawn(move || {
        let t = Instant::now();
        match LlamaEngine::load(&path) {
            Ok(engine) => {
                let engine: Arc<dyn LlmEngine> = Arc::new(engine);
                // Warm up: reads the instructions once so they're remembered,
                // making the first real dictation as quick as the rest.
                let _ = llm::cleanup::tidy(&*engine, "so um this is just a quick warm up", &[], Duration::from_secs(30));
                let state = app.state::<AppState>();
                // The user may have switched the tidy-up off while it loaded.
                if !state.settings.read().ai_tidy.unwrap_or(false) {
                    set_llm_status(&app, EngineStatus::Off);
                    return;
                }
                *state.llm.write() = Some(engine);
                log::info!("loaded AI model {name} in {} ms", t.elapsed().as_millis());
                set_llm_status(&app, EngineStatus::Ready(name));
            }
            Err(e) => {
                log::error!("AI model load failed: {e:#}");
                set_llm_status(&app, EngineStatus::Error(format!("{e:#}")));
            }
        }
    });
}

fn set_llm_status(app: &AppHandle, status: EngineStatus) {
    *app.state::<AppState>().llm_status.write() = status.clone();
    let _ = app.emit("llm-status", status);
}

fn set_status(app: &AppHandle, status: EngineStatus) {
    *app.state::<AppState>().engine_status.write() = status.clone();
    let _ = app.emit("engine-status", status);
}
