//! The dictation pipeline:
//! hotkey -> capture -> trim -> speech-to-text -> cleanup -> insert at cursor.

use crate::audio::process;
use crate::cleanup::{self, CleanupOptions};
use crate::context;
use crate::indicator;
use crate::insert;
use crate::models;
use crate::settings::EmailFormatting;
use crate::state::{AppState, EngineStatus, Phase};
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

#[derive(Debug, Clone, Serialize)]
pub struct DictationResult {
    pub raw: String,
    pub text: String,
    pub app: String,
    pub audio_ms: u64,
    pub stt_ms: u64,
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
                    indicator::show_then_hide(&app, "error", "Didn't catch that", Duration::from_millis(1500));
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
    let opts = SttOptions {
        language: (settings.language != "auto").then(|| settings.language.clone()),
        prompt: Some(STYLE_PROMPT.into()),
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
    let mut text = cleanup::clean(
        &raw,
        CleanupOptions {
            remove_fillers: settings.remove_fillers,
            spoken_commands: settings.spoken_commands,
            email,
        },
    );
    if text.trim().is_empty() {
        return Ok(None);
    }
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
        total_ms: t0.elapsed().as_millis() as u64,
    };
    log::info!(
        "dictated {} ms of audio: speech {} ms, total {} ms",
        result.audio_ms, result.stt_ms, result.total_ms
    );
    Ok(Some(result))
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
    if !models::is_installed(&state.models_dir, info) {
        set_status(app, EngineStatus::NoModel);
        return;
    }
    let path = models::model_path(&state.models_dir, info);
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

fn set_status(app: &AppHandle, status: EngineStatus) {
    *app.state::<AppState>().engine_status.write() = status.clone();
    let _ = app.emit("engine-status", status);
}
