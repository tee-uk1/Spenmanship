//! Shared application state.

use crate::audio::Recorder;
use crate::context::ForegroundApp;
use crate::hardware::Hardware;
use crate::settings::Settings;
use crate::llm::LlmEngine;
use crate::store::Store;
use crate::stt::SpeechEngine;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum EngineStatus {
    /// No model chosen or downloaded yet.
    NoModel,
    /// Switched off in settings (AI tidy-up only).
    Off,
    Loading(String),
    Ready(String),
    Error(String),
}

#[derive(Debug, Clone, Copy)]
pub enum Phase {
    Idle,
    Recording { started: Instant, hands_free: bool, command: bool },
    Processing,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub settings: RwLock<Settings>,
    pub hardware: Hardware,
    pub recorder: Recorder,
    pub engine: RwLock<Option<Arc<dyn SpeechEngine>>>,
    pub engine_status: RwLock<EngineStatus>,
    /// The AI tidy-up model, when switched on and loaded.
    pub llm: RwLock<Option<Arc<dyn LlmEngine>>>,
    pub llm_status: RwLock<EngineStatus>,
    /// History, dictionary and snippets.
    pub store: Store,
    pub phase: Mutex<Phase>,
    /// The app the user was in when they pressed the hotkey.
    pub target: Mutex<ForegroundApp>,
    pub downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Why a shortcut couldn't be registered at startup (e.g. taken by another app).
    pub hotkey_error: RwLock<Option<String>>,
    /// Bumped every time the indicator changes, so stale "hide" timers do nothing.
    pub indicator_gen: AtomicU64,
}

impl AppState {
    pub fn new(data_dir: PathBuf, hardware: Hardware) -> Self {
        let models_dir = data_dir.join("models");
        let settings = Settings::load(&data_dir);
        let store = Store::open(&data_dir).unwrap_or_else(|e| {
            // Dictation still works; history and the dictionary just won't be kept.
            log::error!("database unavailable, using a temporary one: {e:#}");
            Store::in_memory().expect("in-memory database")
        });
        Self {
            data_dir,
            models_dir,
            settings: RwLock::new(settings),
            hardware,
            recorder: Recorder::default(),
            engine: RwLock::new(None),
            engine_status: RwLock::new(EngineStatus::NoModel),
            llm: RwLock::new(None),
            llm_status: RwLock::new(EngineStatus::Off),
            store,
            phase: Mutex::new(Phase::Idle),
            target: Mutex::new(ForegroundApp::default()),
            downloads: Mutex::new(HashMap::new()),
            hotkey_error: RwLock::new(None),
            indicator_gen: AtomicU64::new(0),
        }
    }
}
