//! The dictation pipeline:
//! hotkey -> capture -> trim -> speech-to-text -> cleanup -> insert at cursor.

use crate::audio::{autostop::AutoStop, process};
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
use crate::styles::{self, Style};
use crate::stt::{parakeet::ParakeetEngine, whisper::WhisperEngine, SpeechEngine, SttOptions};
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
    /// The writing style used for the app ("casual", "formal"...).
    pub style: &'static str,
    pub total_ms: u64,
}

/// Which shortcut was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Dictate at the cursor.
    Dictate,
    /// Rewrite the selected text (command mode).
    Command,
}

pub fn on_hotkey_pressed(app: &AppHandle, key: Key) {
    let state = app.state::<AppState>();
    let phase = *state.phase.lock();
    match phase {
        Phase::Idle => start_recording(app, key == Key::Command),
        Phase::Recording { hands_free: true, .. } if key == Key::Dictate => finish(app),
        _ => {}
    }
}

pub fn on_hotkey_released(app: &AppHandle, key: Key) {
    let state = app.state::<AppState>();
    let mut phase = state.phase.lock();
    let Phase::Recording { started, hands_free: false, command } = *phase else { return };
    if command != (key == Key::Command) {
        return;
    }
    let tapped = started.elapsed().as_millis() < TAP_MS;
    if tapped && command {
        // Command mode is hold-to-talk only.
        *phase = Phase::Idle;
        drop(phase);
        let _ = state.recorder.stop();
        indicator::show_then_hide(
            app,
            "error",
            "Select text, then hold the key while you say what to change",
            Duration::from_secs(3),
        );
    } else if tapped {
        *phase = Phase::Recording { started, hands_free: true, command: false };
        drop(phase);
        let msg = if state.settings.read().auto_stop {
            "Listening hands-free · stops when you pause"
        } else {
            "Listening hands-free · press again to finish"
        };
        indicator::show(app, "hands_free", msg);
    } else {
        drop(phase);
        finish(app);
    }
}

fn start_recording(app: &AppHandle, command: bool) {
    let state = app.state::<AppState>();
    if command {
        if let Err(msg) = command_mode_ready(&state) {
            indicator::show_then_hide(app, "error", msg, Duration::from_secs(4));
            return;
        }
    }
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
    let auto_stop = parking_lot::Mutex::new(AutoStop::new());
    let started = Instant::now();
    let result = state.recorder.start(mic, move |level| {
        let _ = level_app.emit_to(indicator::LABEL, "audio-level", level);
        if auto_stop.lock().push(level, started.elapsed().as_millis() as u64).is_some() {
            let state = level_app.state::<AppState>();
            let hands_free = matches!(*state.phase.lock(), Phase::Recording { hands_free: true, .. });
            if hands_free && state.settings.read().auto_stop {
                // Not from this audio callback: stopping waits for it to return.
                let app = level_app.clone();
                std::thread::spawn(move || finish(&app));
            }
        }
    });
    match result {
        Ok(()) => {
            *state.phase.lock() = Phase::Recording { started: Instant::now(), hands_free: false, command };
            let msg = if command { "Listening · say how to change the selected text" } else { "Listening" };
            indicator::show(app, "listening", msg);
        }
        Err(e) => {
            log::error!("could not start recording: {e:#}");
            indicator::show_then_hide(app, "error", format!("{e:#}"), Duration::from_secs(4));
        }
    }
}

fn finish(app: &AppHandle) {
    let state = app.state::<AppState>();
    let command = {
        let mut phase = state.phase.lock();
        let Phase::Recording { command, .. } = *phase else { return };
        *phase = Phase::Processing;
        command
    };
    indicator::show(app, "processing", if command { "Working out the change" } else { "Writing" });
    let app = app.clone();
    std::thread::Builder::new()
        .name("dictation".into())
        .spawn(move || {
            let outcome = if command { process_command(&app) } else { process_recording(&app) };
            let state = app.state::<AppState>();
            *state.phase.lock() = Phase::Idle;
            match outcome {
                Ok(Some(result)) => {
                    if command {
                        indicator::show_then_hide(&app, "done", "Done · Ctrl+Z undoes it", Duration::from_secs(2));
                    } else {
                        indicator::show_then_hide(&app, "done", "Done", Duration::from_millis(700));
                    }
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

/// What the speech model heard in the recording that just ended.
struct Heard {
    segments: Vec<crate::stt::Segment>,
    pauses: Vec<(u32, u32)>,
    audio_ms: u64,
    stt_ms: u64,
    words: Vec<crate::store::DictionaryWord>,
    settings: Settings,
}

/// Stop recording and transcribe. `None` if nothing was said.
fn transcribe_recording(state: &AppState) -> anyhow::Result<Option<Heard>> {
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
    Ok(Some(Heard { segments, pauses: prepared.pauses, audio_ms, stt_ms, words, settings }))
}

/// Command mode needs the AI model.
fn command_mode_ready(state: &AppState) -> Result<(), String> {
    if !state.settings.read().command_mode {
        return Err("Command mode is switched off in Settings".into());
    }
    if state.llm.read().is_some() {
        return Ok(());
    }
    Err(match &*state.llm_status.read() {
        EngineStatus::Loading(_) => "The AI model is still loading…".into(),
        EngineStatus::Error(e) => format!("AI model problem: {e}"),
        _ => "Command mode needs the AI model. Download one in Settings".into(),
    })
}

/// Longest a command-mode rewrite may take.
const COMMAND_BUDGET: Duration = Duration::from_secs(60);

/// Command mode: rewrite the selected text the way the user asked.
fn process_command(app: &AppHandle) -> anyhow::Result<Option<DictationResult>> {
    let t0 = Instant::now();
    let state = app.state::<AppState>();
    let Some(heard) = transcribe_recording(&state)? else { return Ok(None) };
    let instruction = cleanup::join_segments(&heard.segments, &[], false);
    let instruction = instruction.trim();
    if instruction.is_empty() {
        return Ok(None);
    }
    let selection = insert::copy_selection()?
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| anyhow::anyhow!("Select some text first, then hold the command shortcut"))?;
    let llm = state.llm.read().clone().ok_or_else(|| anyhow::anyhow!("The AI model isn't loaded"))?;
    indicator::show(app, "processing", format!("Rewriting: \u{201c}{}\u{201d}", short(instruction, 40)));
    let t_ai = Instant::now();
    let rewritten = llm::command::rewrite(&*llm, instruction, &selection, COMMAND_BUDGET)?;
    let ai_ms = t_ai.elapsed().as_millis() as u64;
    insert::insert_text(&rewritten, heard.settings.insert_method)?;

    let target = state.target.lock().clone();
    let result = DictationResult {
        raw: format!("Command: {instruction}\n\nBefore:\n{selection}"),
        text: rewritten,
        app: target.process,
        audio_ms: heard.audio_ms,
        stt_ms: heard.stt_ms,
        ai_ms,
        ai: true,
        style: "command",
        total_ms: t0.elapsed().as_millis() as u64,
    };
    // Never log what was said or selected: the log file isn't private like History.
    log::info!("command on {} chars: AI {} ms, total {} ms", selection.len(), ai_ms, result.total_ms);
    save_to_history(&state, &heard.settings, &result);
    Ok(Some(result))
}

fn short(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.to_string();
    }
    format!("{}…", t.chars().take(max).collect::<String>().trim_end())
}

fn process_recording(app: &AppHandle) -> anyhow::Result<Option<DictationResult>> {
    let t0 = Instant::now();
    let state = app.state::<AppState>();
    let Some(heard) = transcribe_recording(&state)? else { return Ok(None) };
    let Heard { segments, pauses, audio_ms, stt_ms, words, settings } = heard;

    let target = state.target.lock().clone();
    let style = if settings.app_styles_on { styles::style_for(&target, &settings.app_styles) } else { Style::Normal };
    let email = style != Style::Raw
        && match settings.email_formatting {
            EmailFormatting::Always => true,
            EmailFormatting::Off => false,
            EmailFormatting::Auto => target.is_email(),
        };
    let raw = cleanup::join_segments(&segments, &pauses, email && settings.pause_paragraphs);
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
        // Raw style (code editors) keeps the speaker's exact words.
        let use_ai = settings.ai_tidy.unwrap_or(false) && style != Style::Raw;
        let llm = use_ai.then(|| state.llm.read().clone()).flatten();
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
        styles::apply(style, &cleanup::finish(&tidied, email))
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
        style: style.name(),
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
    let kind = info.engine.clone();
    std::thread::spawn(move || {
        log::info!("loading {name}");
        let t = Instant::now();
        let loaded: anyhow::Result<Arc<dyn SpeechEngine>> = match kind.as_str() {
            "parakeet" => ParakeetEngine::load(&path).map(|e| Arc::new(e) as Arc<dyn SpeechEngine>),
            _ => WhisperEngine::load(&path, english_only).map(|e| Arc::new(e) as Arc<dyn SpeechEngine>),
        };
        match loaded {
            Ok(engine) => {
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
        (llm_wanted(&s), s.llm_model.clone())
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
        log::info!("loading {name}");
        let t = Instant::now();
        match LlamaEngine::load(&path) {
            Ok(engine) => {
                let engine: Arc<dyn LlmEngine> = Arc::new(engine);
                // Warm up: reads the instructions once so they're remembered,
                // making the first real dictation as quick as the rest.
                let _ = llm::cleanup::tidy(&*engine, "so um this is just a quick warm up", &[], Duration::from_secs(30));
                let state = app.state::<AppState>();
                // The user may have switched the tidy-up off while it loaded.
                if !llm_wanted(&state.settings.read()) {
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

/// The AI model is loaded when the tidy-up or command mode is on.
fn llm_wanted(s: &Settings) -> bool {
    s.ai_tidy.unwrap_or(false) || s.command_mode
}

fn set_llm_status(app: &AppHandle, status: EngineStatus) {
    *app.state::<AppState>().llm_status.write() = status.clone();
    let _ = app.emit("llm-status", status);
}

fn set_status(app: &AppHandle, status: EngineStatus) {
    *app.state::<AppState>().engine_status.write() = status.clone();
    let _ = app.emit("engine-status", status);
}
